//! A program on events run on the evaluator, from a script: `ev_script <program> [script]`.
//! Each line of the script is `input <- event` (handed into the input named `input`, as
//! `App::handle_into`), an event alone (handed in where its `to` says), or `? expression` (the
//! value now). Prints what each event sent, how long it took and the memory in use (RSS).
//! For looking into the runtime; a test that needs these steps runs them itself.

use graph_compiler::book::events::App;
use graph_compiler::book::include::Files;
use std::time::Instant;

fn rss_mb() -> f64 {
    std::fs::read_to_string("/proc/self/statm")
        .ok()
        .and_then(|s| s.split_whitespace().nth(1)?.parse::<u64>().ok())
        .map_or(0.0, |pages| (pages * 4096) as f64 / 1e6)
}

fn main() {
    graph_compiler::guard::start();
    let args: Vec<String> = std::env::args().collect();
    let path = std::path::PathBuf::from(args.get(1).expect("ev_script <program> [script]"));
    let source = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let script = args.get(2).map(|s| std::fs::read_to_string(s).unwrap_or_else(|e| panic!("{s}: {e}"))).unwrap_or_default();
    let t = Instant::now();
    let (mut app, first) = match App::with_files(&source, path.parent().map(|p| p.to_path_buf()), Files::Read) {
        Ok(x) => x,
        Err(e) => {
            eprintln!("the start: {e}");
            std::process::exit(1);
        }
    };
    println!("start: {:.0} ms, rss {:.0} MB", t.elapsed().as_secs_f64() * 1e3, rss_mb());
    for s in &first {
        println!("    {s}");
    }
    for line in script.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("//")) {
        let t = Instant::now();
        if let Some(e) = line.strip_prefix('?') {
            match app.show(e.trim()) {
                Ok(v) => println!("{} = {v}", e.trim()),
                Err(err) => println!("{} : {err}", e.trim()),
            }
            continue;
        }
        let r = match line.split_once(" <- ") {
            Some((input, e)) => app.handle_into(input.trim(), e.trim()),
            None => app.handle(line),
        };
        match r {
            Ok(out) => {
                println!("{line}: {:.1} ms, rss {:.0} MB", t.elapsed().as_secs_f64() * 1e3, rss_mb());
                for s in &out {
                    println!("    {s}");
                }
            }
            Err(e) => {
                println!("{line}: {e}");
                std::process::exit(1);
            }
        }
    }
}
