//! Where a cold compile's time goes: each step of `cargo graph lint` timed in a fresh process
//! (the library read, the program lowered, Rust generated), then the same lint again in the
//! same process (what is read once a process is then read already).
//!
//!     cargo run --release -p cargo-graph --example cold -- <file> [dir]
//!
//! Prints each step's time in milliseconds and the peak resident size.

use std::time::Instant;

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

fn lint(text: &str, dir: &std::path::Path) -> (f64, f64) {
    let t = Instant::now();
    let mut c = graph_compiler::Source::text(text)
        .relative_to(Some(dir.to_path_buf()))
        .lower()
        .unwrap_or_else(|d| panic!("{}", d.message));
    let lowered = ms(t);
    let t = Instant::now();
    graph_codegen::generate(&mut c, graph_codegen::Tooling::Without).unwrap_or_else(|d| panic!("{}", d.message));
    (lowered, ms(t))
}

fn main() {
    graph_compiler::guard::start();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let file = args.first().expect("usage: cold <file> [dir]");
    let dir = std::path::PathBuf::from(args.get(1).cloned().unwrap_or_else(|| ".".into()));
    let text = std::fs::read_to_string(file).unwrap();
    let start = Instant::now();
    if std::env::var("COLD_PARSE").is_ok() {
        let t = Instant::now();
        let p = graph_syntax::book::parse_program_str(graph_compiler::book::library::LIBRARY_SOURCE).unwrap();
        println!("library read alone: {:.1} ms ({} items)", ms(t), p.items.len());
        let t = Instant::now();
        let ts = graph_syntax::tokens(graph_compiler::book::library::LIBRARY_SOURCE).unwrap();
        println!("  its tokens alone: {:.1} ms", ms(t));
        let t = Instant::now();
        drop(graph_syntax::book::parse_program(ts));
        println!("  its tree from the tokens: {:.1} ms", ms(t));
    }
    let (l, g) = lint(&text, &dir);
    println!("first lint: lower {l:.1} ms, generate {g:.1} ms");
    if let Ok(n) = std::env::var("GRAPH_FIELD_PROFILE") {
        let (total, top) = graph_compiler::book::field_profile_take(n.parse().unwrap_or(30));
        println!("fields worked out: {total}");
        for (k, n) in top {
            println!("  {n:>9} {k}");
        }
    }
    let (l, g) = lint(&text, &dir);
    println!("second lint: lower {l:.1} ms, generate {g:.1} ms");
    let rss = std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("VmHWM")).map(|l| l.split_whitespace().nth(1).unwrap_or("").to_string()))
        .unwrap_or_default();
    println!("total {:.1} ms, peak RSS {rss} kB", ms(start));
}
