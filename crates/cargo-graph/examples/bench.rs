//! How long the compiler takes on a program in the book's notation: parse, evaluate, lower
//! and generate Rust.
//!
//!     cargo run --release -p cargo-graph --example bench -- <file> [times] [dir] [out]
//!
//! `dir` is what the program's `include`s are relative to; `out`, if given, is a file the
//! generated Rust is written to.

use std::time::Instant;

const USAGE: &str =
    "usage: cargo run --release -p cargo-graph --example bench -- <file> [times] [dir] [out]";

fn main() {
    graph_compiler::guard::start();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(file) = args.first() else {
        eprintln!("{USAGE}");
        std::process::exit(2);
    };
    let n: usize = match args.get(1).map(|s| s.parse()) {
        None => 5,
        Some(Ok(n)) => n,
        Some(Err(_)) => {
            eprintln!("`times` is a number\n{USAGE}");
            std::process::exit(2);
        }
    };
    let dir = std::path::PathBuf::from(args.get(2).cloned().unwrap_or_else(|| ".".into()));
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{file}: {e}");
            std::process::exit(1);
        }
    };
    let mut best = u128::MAX;
    let mut len = 0;
    let mut code = String::new();
    for _ in 0..n {
        let ts: proc_macro2::TokenStream = text.parse().unwrap();
        let t0 = Instant::now();
        let mut c = graph_compiler::Source::tokens(ts)
            .relative_to(Some(dir.clone()))
            .lower()
            .unwrap_or_else(|d| panic!("{}", d.message));
        let out = graph_codegen::generate(&mut c, graph_codegen::Tooling::With)
            .unwrap_or_else(|d| panic!("{}", d.message));
        code = out.to_string();
        len = code.len();
        best = best.min(t0.elapsed().as_millis());
    }
    let rss = std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmRSS"))
                .map(|l| l.to_string())
        })
        .unwrap_or_default();
    if let Some(p) = args.get(3) {
        std::fs::write(p, &code).unwrap();
    }
    println!("{file}: best of {n}: {best} ms, {len} bytes of Rust, {rss}");
}
