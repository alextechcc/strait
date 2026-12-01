//! How long the evaluator takes on a program that works over a text (a lexer, ROADMAP §5):
//! the program, with the first `n` chars of a file given to it as `input`, evaluated, and the
//! values at the paths asked shown.
//!
//!     cargo run --release -p graph-compiler --example textbench -- <program> <file> <n> <path>...
//!
//! `-` for `file` gives no `input`; a path written `path?` prints the set the value is known
//! to be in. Prints the time of each step and the peak memory.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

/// The bytes the program holds now, and at most (the allocator's own count, beside the
/// resident size the system reports).
struct Counting;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl std::alloc::GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: std::alloc::Layout) -> *mut u8 {
        let n = LIVE.fetch_add(l.size(), Ordering::Relaxed) + l.size();
        PEAK.fetch_max(n, Ordering::Relaxed);
        unsafe { std::alloc::System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: std::alloc::Layout) {
        LIVE.fetch_sub(l.size(), Ordering::Relaxed);
        unsafe { std::alloc::System.dealloc(p, l) }
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

fn main() {
    graph_compiler::guard::start();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        eprintln!("usage: textbench <program> <file|-> <n> <path>...");
        std::process::exit(2);
    }
    let mut src = std::fs::read_to_string(&args[0]).expect("the program");
    if args[1] != "-" {
        let n: usize = args[2].parse().expect("n");
        let text = std::fs::read_to_string(&args[1]).expect("the input");
        let input: String = text.chars().take(n).collect();
        src.push_str(&format!("\ninput: {};\n", literal(&input)));
        eprintln!("input: {} chars", input.chars().count());
    }
    let t0 = Instant::now();
    let p = match graph_compiler::Source::text(&src).evaluate() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{}", e.render(Some(&args[0]), Some(&src)));
            std::process::exit(1);
        }
    };
    eprintln!("evaluated in {} ms", t0.elapsed().as_millis());
    for path in &args[3..] {
        let t = Instant::now();
        // `path?` asks for the set the value is known to be in
        if let Some(path) = path.strip_suffix('?') {
            match p.type_of(path) {
                Ok(s) => println!("{path} in {s}"),
                Err(e) => println!("{path}: {}", e.render(Some(&args[0]), Some(&src))),
            }
            continue;
        }
        match p.show(path) {
            Ok(s) => {
                let s = if s.len() > 400 { format!("{}… ({} bytes)", &s[..s.char_indices().nth(400).map(|x| x.0).unwrap_or(s.len())], s.len()) } else { s };
                println!("{path} = {s}");
            }
            Err(e) => println!("{path}: {}", e.render(Some(&args[0]), Some(&src))),
        }
        eprintln!("{path}: {} ms", t.elapsed().as_millis());
    }
    eprintln!("total {} ms; {}", t0.elapsed().as_millis(), peak());
    if std::env::var("GRAPH_FIELD_PROFILE").is_ok() {
        let (total, top) = graph_compiler::book::field_profile_take(24);
        eprintln!("fields worked out: {total}");
        for (k, n) in top {
            eprintln!("  {n:>9} {k}");
        }
    }
}

/// A text written as the language writes it, in double quotes.
fn literal(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn peak() -> String {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("VmHWM")).map(|l| l.split_whitespace().skip(1).collect::<Vec<_>>().join(" ")))
        .map(|m| format!("peak memory {m}, allocated at most {} kB", PEAK.load(Ordering::Relaxed) / 1024))
        .unwrap_or_default()
}
