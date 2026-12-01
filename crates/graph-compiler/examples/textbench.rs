//! How long the evaluator takes on a program that works over a text (a lexer, ROADMAP §5):
//! the program, with the first `n` chars of a file given to it as `input`, evaluated, and the
//! values at the paths asked shown.
//!
//!     cargo run --release -p graph-compiler --example textbench -- <program> <file> <n> <path>...
//!
//! `-` for `file` gives no `input`; a path written `path?` prints the set the value is known
//! to be in. Prints the time of each step and the peak memory. `HEAP_PROFILE=n` follows one
//! allocation in n and prints, at the end, what of those is still held, by where it was made.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

/// The bytes the program holds now, and at most (the allocator's own count, beside the
/// resident size the system reports).
struct Counting;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl std::alloc::GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: std::alloc::Layout) -> *mut u8 {
        // (the evaluator works on one thread: a plain load and store, not a locked add, so
        // that counting costs the allocator nothing it would not otherwise pay)
        let n = LIVE.load(Ordering::Relaxed) + l.size();
        LIVE.store(n, Ordering::Relaxed);
        if n > PEAK.load(Ordering::Relaxed) {
            PEAK.store(n, Ordering::Relaxed);
        }
        let p = unsafe { std::alloc::System.alloc(l) };
        prof::alloc(p, l.size());
        prof::count(l.size());
        p
    }
    /// (the system's own, which may grow a block where it is: the default moves it)
    unsafe fn realloc(&self, p: *mut u8, l: std::alloc::Layout, new_size: usize) -> *mut u8 {
        if prof::any_on() {
            // (followed allocations are counted by where they are made: the long way)
            let q = unsafe { self.alloc(std::alloc::Layout::from_size_align_unchecked(new_size, l.align())) };
            if !q.is_null() {
                unsafe { std::ptr::copy_nonoverlapping(p, q, l.size().min(new_size)) };
                unsafe { self.dealloc(p, l) };
            }
            return q;
        }
        let n = LIVE.load(Ordering::Relaxed).wrapping_sub(l.size()) + new_size;
        LIVE.store(n, Ordering::Relaxed);
        if n > PEAK.load(Ordering::Relaxed) {
            PEAK.store(n, Ordering::Relaxed);
        }
        unsafe { std::alloc::System.realloc(p, l, new_size) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: std::alloc::Layout) {
        LIVE.store(LIVE.load(Ordering::Relaxed).wrapping_sub(l.size()), Ordering::Relaxed);
        prof::free(p);
        unsafe { std::alloc::System.dealloc(p, l) }
    }
}

/// A sampling heap profiler (`HEAP_PROFILE=n`: one allocation in n is followed, with where it
/// was made; at the end, what of those is still held, by where).
mod prof {
    use std::cell::Cell;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::Mutex;
    pub static ON: AtomicBool = AtomicBool::new(false);
    /// Whether allocations are followed or counted by where they are made.
    pub fn any_on() -> bool {
        ON.load(Ordering::Relaxed) || COUNT_ON.load(Ordering::Relaxed)
    }
    pub static EVERY: AtomicUsize = AtomicUsize::new(1000);
    static N: AtomicUsize = AtomicUsize::new(0);
    static LIVE: Mutex<Option<HashMap<usize, (usize, std::backtrace::Backtrace)>>> = Mutex::new(None);
    thread_local!(static IN: Cell<bool> = const { Cell::new(false) });
    pub fn alloc(p: *mut u8, size: usize) {
        if !ON.load(Ordering::Relaxed) || IN.with(|i| i.get()) {
            return;
        }
        // (one byte in `EVERY`, so a large block is as likely to be followed as many small
        // ones: each followed block stands for `EVERY` bytes)
        let every = EVERY.load(Ordering::Relaxed);
        let before = N.fetch_add(size, Ordering::Relaxed);
        let samples = (before + size) / every - before / every;
        if samples == 0 {
            return;
        }
        IN.with(|i| i.set(true));
        let bt = std::backtrace::Backtrace::force_capture();
        if let Ok(mut m) = LIVE.lock() {
            m.get_or_insert_with(HashMap::new).insert(p as usize, (samples, bt));
        }
        IN.with(|i| i.set(false));
    }
    /// (`ALLOC_PROFILE=n`: one allocation in n counted by where it was made, kept or not)
    pub static COUNT_ON: AtomicBool = AtomicBool::new(false);
    static MADE: Mutex<Option<Vec<std::backtrace::Backtrace>>> = Mutex::new(None);
    pub fn count(size: usize) {
        let _ = size;
        if !COUNT_ON.load(Ordering::Relaxed) || IN.with(|i| i.get()) {
            return;
        }
        if N.fetch_add(1, Ordering::Relaxed) % EVERY.load(Ordering::Relaxed) != 0 {
            return;
        }
        IN.with(|i| i.set(true));
        let bt = std::backtrace::Backtrace::force_capture();
        if let Ok(mut m) = MADE.lock() {
            m.get_or_insert_with(Vec::new).push(bt);
        }
        IN.with(|i| i.set(false));
    }
    pub fn count_report() {
        COUNT_ON.store(false, Ordering::Relaxed);
        IN.with(|i| i.set(true));
        let m = MADE.lock().unwrap().take().unwrap_or_default();
        let mut by: HashMap<String, usize> = HashMap::new();
        for bt in m.iter() {
            let text = bt.to_string();
            // (by the places in the compiler's source, innermost first: inlined frames have
            // no crate in their names)
            let lines: Vec<&str> = text.lines().map(str::trim).collect();
            let mut frames: Vec<String> = Vec::new();
            for (i, l) in lines.iter().enumerate() {
                if let Some(at) = l.strip_prefix("at ./crates/") {
                    if at.contains("examples/textbench") {
                        continue;
                    }
                    let name = lines.get(i.wrapping_sub(1)).map(|n| n.split_once(": ").map_or(*n, |x| x.1)).unwrap_or("");
                    let name: String = name.split('<').next().unwrap_or(name).chars().take(30).collect();
                    frames.push(format!("{name}@{}", at.trim_start_matches("graph-compiler/src/")));
                }
            }
            if frames.is_empty() && std::env::var("ALLOC_RAW").is_ok() {
                eprintln!("RAW: {}", text.lines().take(40).collect::<Vec<_>>().join(" / "));
            }
            let depth = std::env::var("ALLOC_DEPTH").ok().and_then(|v| v.parse().ok()).unwrap_or(3);
            let grep = std::env::var("ALLOC_GREP").unwrap_or_default();
            let key = frames.iter().take(depth).cloned().collect::<Vec<_>>().join(" < ");
            if !grep.is_empty() && !frames.iter().take(2).any(|f| f.contains(grep.as_str())) {
                continue;
            }
            *by.entry(key).or_default() += 1;
        }
        let mut v: Vec<_> = by.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1));
        eprintln!("ALLOCATIONS by where made ({} sampled):", m.len());
        for (k, n) in v.iter().take(40) {
            eprintln!("{n:>7}  {}", k.chars().take(3000).collect::<String>());
        }
    }
    pub fn free(p: *mut u8) {
        if !ON.load(Ordering::Relaxed) || IN.with(|i| i.get()) {
            return;
        }
        IN.with(|i| i.set(true));
        if let Ok(mut m) = LIVE.lock() {
            if let Some(m) = m.as_mut() {
                m.remove(&(p as usize));
            }
        }
        IN.with(|i| i.set(false));
    }
    /// What the followed allocations still held were made by: by the innermost frames of
    /// the compiler, each with its bytes (times the sampling).
    pub fn report() {
        ON.store(false, Ordering::Relaxed);
        IN.with(|i| i.set(true));
        let m = LIVE.lock().unwrap().take().unwrap_or_default();
        let every = EVERY.load(Ordering::Relaxed);
        let mut by: HashMap<String, usize> = HashMap::new();
        for (_, (size, bt)) in m.iter() {
            *by.entry(places(&bt.to_string(), 4)).or_default() += size * every;
            let _ = size;
        }
        let mut v: Vec<_> = by.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1));
        eprintln!("HEAP held, by where made:");
        for (k, b) in v.iter().take(45) {
            eprintln!("{:>8.1} MB  {}", *b as f64 / 1e6, k.chars().take(300).collect::<String>());
        }
    }
    /// The places in the compiler's source a backtrace went through, innermost first (inlined
    /// frames have no crate in their names).
    fn places(text: &str, n: usize) -> String {
        let lines: Vec<&str> = text.lines().map(str::trim).collect();
        let mut frames: Vec<String> = Vec::new();
        for (i, l) in lines.iter().enumerate() {
            if let Some(at) = l.strip_prefix("at ./crates/") {
                if at.contains("examples/textbench") {
                    continue;
                }
                let name = lines.get(i.wrapping_sub(1)).map(|n| n.split_once(": ").map_or(*n, |x| x.1)).unwrap_or("");
                let name: String = name.split('<').next().unwrap_or(name).chars().take(30).collect();
                frames.push(format!("{name}@{}", at.trim_start_matches("graph-compiler/src/")));
            }
        }
        frames.iter().take(n).cloned().collect::<Vec<_>>().join(" < ")
    }
}
#[global_allocator]
static ALLOC: Counting = Counting;

fn main() {
    // (`BIG_STACK=1`: on a thread with a stack so large the evaluator never moves to a stack of
    // its own, so that the heap profiles see every frame)
    if std::env::var("BIG_STACK").is_ok() {
        let t = std::thread::Builder::new().stack_size(3 << 30).spawn(run).expect("a thread");
        t.join().expect("the run");
        return;
    }
    run();
}

fn run() {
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
    if let Some(n) = std::env::var("ALLOC_PROFILE").ok().and_then(|v| v.parse().ok()) {
        prof::EVERY.store(n, Ordering::Relaxed);
        prof::COUNT_ON.store(true, Ordering::Relaxed);
    }
    if let Some(n) = std::env::var("HEAP_PROFILE").ok().and_then(|v| v.parse().ok()) {
        prof::EVERY.store(n, Ordering::Relaxed);
        prof::ON.store(true, Ordering::Relaxed);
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
    if std::env::var("HEAP_PROFILE").is_ok() {
        prof::report();
    }
    if std::env::var("ALLOC_PROFILE").is_ok() {
        prof::count_report();
    }
    let counts: std::collections::HashMap<_, _> = graph_compiler::book::scope_counts().into_iter().collect();
    for (k, n) in graph_compiler::book::ticks_take() {
        let c = counts.get(k).copied().unwrap_or(0);
        eprintln!("  tick {n:>12} {k} {c} {}", if c > 0 { n / c } else { 0 });
    }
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
        .map(|m| format!("peak memory {m}, allocated at most {} kB, now {} kB", PEAK.load(Ordering::Relaxed) / 1024, LIVE.load(Ordering::Relaxed) / 1024))
        .unwrap_or_default()
}
