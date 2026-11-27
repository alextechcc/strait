//! How long a program on events takes to start and to handle each event, and the memory it
//! holds after each: `cargo run --release -p graph-html --example ev_bench -- <program> <n>`,
//! `<program>` one of `counter`, `todos`, `todomvc`. Each event is handed in as a host does
//! (the web REPL: the event, then the page as HTML and the log).

use graph_html::run::{Out, Running};
use std::path::PathBuf;
use std::time::Instant;

fn resident_mb() -> f64 {
    std::fs::read_to_string("/proc/self/statm")
        .ok()
        .and_then(|s| s.split_whitespace().nth(1)?.parse::<u64>().ok())
        .map_or(0.0, |pages| (pages * 4096) as f64 / 1e6)
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The program, and the `i`-th event handed in.
fn program(which: &str) -> (PathBuf, Box<dyn Fn(usize) -> String>) {
    match which {
        "counter" => (
            root().join("crates/graph/examples/state/counter.graph"),
            Box::new(|i| match i % 5 {
                4 => "Reset: { to: apples }".into(),
                k if k % 2 == 0 => "Inc: { to: apples }".into(),
                _ => "Inc: { to: pears }".into(),
            }),
        ),
        "todos" => (
            root().join("crates/graph/examples/state/todos.graph"),
            // add one, toggle it, delete it: the rows deleted stay (they are things)
            Box::new(|i| {
                let n = i / 3;
                match i % 3 {
                    0 => format!("Add: {{ to: todos, value: \"todo {n}\" }}"),
                    1 => format!("Toggle: {{ to: todos.rows.at[{n}] }}"),
                    _ => format!("Delete: {{ to: todos.rows.at[{n}] }}"),
                }
            }),
        ),
        "todomvc" => (
            root().join("crates/graph-web/examples/todomvc.graph"),
            // two added, the first toggled, then both destroyed: the list stays short
            Box::new(|i| {
                // (a todo's number is the number of the step that added it: each event here
                // is a step)
                let k = i / 5;
                let (a, b) = (5 * k + 1, 5 * k + 2);
                match i % 5 {
                    0 => format!("NewTodo: {{ to: todomvc, value: \"todo {a}\" }}"),
                    1 => format!("NewTodo: {{ to: todomvc, value: \"todo {b}\" }}"),
                    2 => format!("Toggle: {{ to: todomvc, which: {a} }}"),
                    3 => format!("Destroy: {{ to: todomvc, which: {a} }}"),
                    _ => format!("Destroy: {{ to: todomvc, which: {b} }}"),
                }
            }),
        ),
        other => panic!("no program `{other}`: counter, todos or todomvc"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let which = args.get(1).map(String::as_str).unwrap_or("counter");
    let n: usize = args.get(2).and_then(|a| a.parse().ok()).unwrap_or(20);
    let quiet = args.iter().any(|a| a == "-q");
    let (path, event) = program(which);
    let m0 = resident_mb();
    let t = Instant::now();
    let (mut run, first) = Running::from_file(&path).unwrap_or_else(|e| panic!("{e}"));
    let html = run.page_html("page").unwrap_or_else(|e| panic!("{e}"));
    if std::env::var("TRACE").is_ok() {
        let tr: Vec<String> = graph_compiler::book::events::trace_take().iter().map(|(k, t, n)| format!("{k} {t:.0}/{n}")).collect();
        println!("   {}", tr.join(", "));
    }
    println!("start: {:.0} ms, {} outs, page {} bytes, rss {:.0} MB (before {:.0} MB)", t.elapsed().as_secs_f64() * 1e3, first.len(), html.len(), resident_mb(), m0);
    if std::env::var("LOG").is_ok() {
        for l in run.log() {
            println!("   | {}", if l.len() > 200 { &l[..200] } else { &l });
        }
    }
    let _ = graph_compiler::book::events::profile_take();
    let mut times = Vec::new();
    for i in 0..n {
        let e = event(i);
        if i == n / 2 {
            // (the profile is of the second half)
            let _ = graph_compiler::book::events::profile_take();
        }
        let t = Instant::now();
        let out = run.handle(&e).unwrap_or_else(|err| panic!("event {i} `{e}`: {err}"));
        let t_handle = t.elapsed().as_secs_f64() * 1e3;
        let th = Instant::now();
        let html = run.page_html("page").unwrap_or_else(|e| panic!("{e}"));
        let t_html = th.elapsed().as_secs_f64() * 1e3;
        let log = run.log();
        if std::env::var("TRACE").is_ok() {
            let tr: Vec<String> = graph_compiler::book::events::trace_take().iter().map(|(k, t, n)| format!("{k} {t:.0}/{n}")).collect();
            println!("   page_html {t_html:.0}; {}", tr.join(", "));
        }
        let ms = t.elapsed().as_secs_f64() * 1e3;
        times.push(ms);
        let commands: usize = out.iter().map(|o| if let Out::Patch { commands, .. } = o { commands.len() } else { 0 }).sum();
        if !quiet || i % 20 == 19 || i + 1 == n {
            println!(
                "event {i:>3} {e:<45} {ms:>8.1} ms (handle {t_handle:>8.1}) {commands:>2} commands, page {:>6} B, log {:>4}, rss {:>6.0} MB",
                html.len(),
                log.len(),
                resident_mb()
            );
        }
    }
    if std::env::var("GRAPH_PROFILE").is_ok() {
        let all = graph_compiler::book::events::profile_take();
        for (k, n) in all.iter().filter(|(k, _)| !k.starts_with("MISS")).take(40) {
            println!("   prof {n:>9} {k}");
        }
        for (k, n) in all.iter().filter(|(k, _)| k.starts_with("MISS")).take(40) {
            println!("   prof {n:>9} {k}");
        }
    }
    if !times.is_empty() {
        let mut s = times.clone();
        s.sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!(
            "events: {n}, mean {:.1} ms, median {:.1} ms, max {:.1} ms, rss {:.0} MB",
            times.iter().sum::<f64>() / n as f64,
            s[n / 2],
            s[n - 1],
            resident_mb()
        );
    }
}
