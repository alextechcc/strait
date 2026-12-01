//! How long a program on events takes to start and to handle each event, and the memory it
//! holds after each: `cargo run --release -p graph-html --example ev_bench -- <program> <n>`,
//! `<program>` one of `counter` (two counters on a page, `crates/graph/examples/state/
//! counter.graph`), `thermostat` (`examples/events/07_thermostat.graph`) or `todomvc`
//! (`crates/graph-web/examples/todomvc.graph`: five todos added, then clicks on the first
//! row's box). Each event is handed in as a host does (the event as the browser reports it or
//! as Rust writes it, then the page as HTML). `-q` prints every tenth event only;
//! `SHOW_COMMANDS=1` prints the commands the page is sent.

use graph_html::run::{path_of, BrowserEvent, Out, Running};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

/// The heap in use, counted as it is allocated and freed (what the program holds, whatever
/// the allocator keeps from the system).
struct Counting;
static LIVE: AtomicUsize = AtomicUsize::new(0);
unsafe impl std::alloc::GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: std::alloc::Layout) -> *mut u8 {
        LIVE.fetch_add(l.size(), Ordering::Relaxed);
        let p = unsafe { std::alloc::System.alloc(l) };
        prof::alloc(p, l.size());
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: std::alloc::Layout) {
        LIVE.fetch_sub(l.size(), Ordering::Relaxed);
        prof::free(p);
        unsafe { std::alloc::System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: std::alloc::Layout, n: usize) -> *mut u8 {
        LIVE.fetch_add(n, Ordering::Relaxed);
        LIVE.fetch_sub(l.size(), Ordering::Relaxed);
        prof::free(p);
        let q = unsafe { std::alloc::System.realloc(p, l, n) };
        prof::alloc(q, n);
        q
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
    pub static EVERY: AtomicUsize = AtomicUsize::new(1000);
    static N: AtomicUsize = AtomicUsize::new(0);
    static LIVE: Mutex<Option<HashMap<usize, (usize, std::backtrace::Backtrace)>>> = Mutex::new(None);
    thread_local!(static IN: Cell<bool> = const { Cell::new(false) });
    pub fn alloc(p: *mut u8, size: usize) {
        if !ON.load(Ordering::Relaxed) || IN.with(|i| i.get()) {
            return;
        }
        if N.fetch_add(1, Ordering::Relaxed) % EVERY.load(Ordering::Relaxed) != 0 {
            return;
        }
        IN.with(|i| i.set(true));
        let bt = std::backtrace::Backtrace::force_capture();
        if let Ok(mut m) = LIVE.lock() {
            m.get_or_insert_with(HashMap::new).insert(p as usize, (size, bt));
        }
        IN.with(|i| i.set(false));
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
        let mut by_one: HashMap<String, usize> = HashMap::new();
        for (_, (size, bt)) in m.iter() {
            let text = bt.to_string();
            let frames: Vec<String> = text
                .lines()
                .map(str::trim)
                .filter(|l| l.contains("graph_compiler") || l.contains("graph_html"))
                .map(|l| l.split_once(": ").map_or(l, |x| x.1).split("::h").next().unwrap_or(l).replace("graph_compiler::book::", ""))
                .collect();
            let mut dedup: Vec<String> = Vec::new();
            for f in frames {
                if dedup.last() != Some(&f) {
                    dedup.push(f);
                }
            }
            *by.entry(dedup.iter().take(5).cloned().collect::<Vec<_>>().join(" < ")).or_default() += size * every;
            for f in dedup.iter().take(8) {
                *by_one.entry(f.clone()).or_default() += size * every;
            }
        }
        let mut v: Vec<_> = by.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1));
        eprintln!("HEAP held, by where made (top 5 frames):");
        for (k, b) in v.iter().take(40) {
            eprintln!("{:>8.1} MB  {k}", *b as f64 / 1e6);
        }
        let mut v: Vec<_> = by_one.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1));
        eprintln!("HEAP held, by frame (any of the innermost 8):");
        for (k, b) in v.iter().take(40) {
            eprintln!("{:>8.1} MB  {k}", *b as f64 / 1e6);
        }
    }
}
#[global_allocator]
static COUNTING: Counting = Counting;

fn heap_mb() -> f64 {
    LIVE.load(Ordering::Relaxed) as f64 / 1e6
}

fn resident_mb() -> f64 {
    std::fs::read_to_string("/proc/self/statm")
        .ok()
        .and_then(|s| s.split_whitespace().nth(1)?.parse::<u64>().ok())
        .map_or(0.0, |pages| (pages * 4096) as f64 / 1e6)
}

fn peak_mb() -> f64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    s.lines()
        .find_map(|l| l.strip_prefix("VmHWM:"))
        .and_then(|v| v.trim().trim_end_matches("kB").trim().parse::<f64>().ok())
        .map_or(0.0, |kb| kb / 1e3)
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The key of the first row of TodoMVC's list on the page `html`.
fn first_row(html: &str) -> Option<String> {
    let list = &html[html.find("id=\"todo-list\"")?..];
    let li = list.split("<li ").nth(1)?;
    Some(li.split("data-key=\"").nth(1)?.split('"').next()?.to_string())
}

/// Hands in the `i`-th event of the program `which`; gives what it was and what it caused.
fn step(which: &str, run: &mut Running, i: usize) -> (String, Vec<Out>) {
    match which {
        "counter" => {
            let e = if i % 2 == 0 { "Inc: { to: apples }" } else { "Inc: { to: pears }" };
            (e.to_string(), run.handle(e).unwrap_or_else(|err| panic!("event {i} `{e}`: {err}")))
        }
        "thermostat" => {
            let e = match i % 3 {
                0 => "Reading: { to: hall, celsius: 31f64 }",
                1 => "Reading: { to: hall, celsius: 19f64 }",
                _ => "SetTarget: { to: hall, celsius: 22f64 }",
            };
            (e.to_string(), run.handle(e).unwrap_or_else(|err| panic!("event {i} `{e}`: {err}")))
        }
        "todomvc" => {
            let html = run.page_html("page").unwrap_or_else(|e| panic!("{e}"));
            let e = if i < 5 {
                let at = path_of(&html, &["new"]).expect("the entry");
                BrowserEvent { at, name: "submit".into(), value: Some(format!("todo {i}")), time_ms: None }
            } else {
                let key = first_row(&html).expect("a row");
                let at = path_of(&html, &[&key, "done"]).expect("the first row's box");
                BrowserEvent::click(at)
            };
            run.interact("page", &e).unwrap_or_else(|err| panic!("event {i}: {err}"))
        }
        other => panic!("no program `{other}`: counter, thermostat or todomvc"),
    }
}

fn main() {
    graph_compiler::guard::start();
    let args: Vec<String> = std::env::args().collect();
    let which = args.get(1).map(String::as_str).unwrap_or("counter").to_string();
    let n: usize = args.get(2).and_then(|a| a.parse().ok()).unwrap_or(20);
    let quiet = args.iter().any(|a| a == "-q");
    let path = match which.as_str() {
        "counter" => root().join("crates/graph/examples/state/counter.graph"),
        "thermostat" => root().join("examples/events/07_thermostat.graph"),
        "todomvc" => root().join("crates/graph-web/examples/todomvc.graph"),
        other => panic!("no program `{other}`: counter, thermostat or todomvc"),
    };
    let m0 = resident_mb();
    let t = Instant::now();
    let (mut run, first) = Running::from_file(&path).unwrap_or_else(|e| panic!("{e}"));
    let html = run.page_html("page").unwrap_or_else(|e| panic!("{e}"));
    println!(
        "start: {:.0} ms, {} outs, page {} bytes, rss {:.0} MB (before {:.0} MB)",
        t.elapsed().as_secs_f64() * 1e3,
        first.len(),
        html.len(),
        resident_mb(),
        m0
    );
    // (followed from after the start: what the events add)
    if let Some(n) = std::env::var("HEAP_PROFILE").ok().and_then(|v| v.parse().ok()) {
        prof::EVERY.store(n, Ordering::Relaxed);
        prof::ON.store(true, Ordering::Relaxed);
    }
    let all = Instant::now();
    let mut times = Vec::new();
    let mut rss = Vec::new();
    for i in 0..n {
        let t = Instant::now();
        let (e, out) = step(&which, &mut run, i);
        let t_handle = t.elapsed().as_secs_f64() * 1e3;
        let html = run.page_html("page").unwrap_or_else(|e| panic!("{e}"));
        let ms = t.elapsed().as_secs_f64() * 1e3;
        times.push(ms);
        rss.push(heap_mb());
        let commands: usize = out.iter().map(|o| if let Out::Patch { commands, .. } = o { commands.len() } else { 0 }).sum();
        // (`SHOW_COMMANDS`: each command the page was sent)
        if std::env::var("SHOW_COMMANDS").is_ok() {
            for o in &out {
                if let Out::Patch { commands, .. } = o {
                    for c in commands {
                        println!("    {c}");
                    }
                }
            }
        }
        if !quiet || i % 10 == 9 || i + 1 == n {
            let e: String = e.chars().take(45).collect();
            println!(
                "event {i:>3} {e:<45} {ms:>8.1} ms (handle {t_handle:>8.1}) {commands:>2} commands, page {:>6} B, heap {:>7.1} MB, rss {:>6.0} MB",
                html.len(),
                heap_mb(),
                resident_mb()
            );
        }
    }
    if std::env::var("HEAP_PROFILE").is_ok() {
        prof::report();
    }
    if !times.is_empty() {
        let mut s = times.clone();
        s.sort_by(|a, b| a.partial_cmp(b).unwrap());
        // (memory per event over the second half: what it grows by once the start is past)
        let h = n / 2;
        let per = if n - h > 1 { (rss[n - 1] - rss[h]) / (n - 1 - h) as f64 } else { 0.0 };
        println!(
            "events: {n}, all {:.2} s, mean {:.1} ms, median {:.1} ms, max {:.1} ms, heap {:.1} MB, rss {:.0} MB, peak {:.0} MB, heap {per:+.2} MB an event (second half)",
            all.elapsed().as_secs_f64(),
            times.iter().sum::<f64>() / n as f64,
            s[n / 2],
            s[n - 1],
            heap_mb(),
            resident_mb(),
            peak_mb()
        );
    }
}
