//! A watchdog on the whole process's memory, for the programs this workspace builds
//! (`cargo graph`, the web REPL, the demos and examples). The evaluator's own budget
//! (`book::eval::Budget`) is checked only between its steps; work outside it (generating
//! Rust, laying it out, a host's own loops) is not. A process that runs away anyway must not
//! take the machine with it: the designer's desktop shares this machine, and an example run
//! outside any memory cap once grew to 17 GB and set off the kernel's OOM killer.
//!
//! `start()` checks the resident memory every 50 ms and stops the process when it passes
//! `GRAPH_MAX_MEMORY_MB` (default `book::eval::MAX_MEMORY_MB`, 2500 MB, below the 3 GB scope
//! every build and test runs in). `GRAPH_MAX_MEMORY_MB=0` turns it off.

use std::sync::Once;
use std::time::Duration;

static STARTED: Once = Once::new();

/// Starts the watchdog once per process; later uses do nothing.
pub fn start() {
    STARTED.call_once(|| {
        let limit = std::env::var("GRAPH_MAX_MEMORY_MB")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(crate::book::eval::MAX_MEMORY_MB);
        if limit == 0 || resident_mb().is_none() {
            return;
        }
        let _ = std::thread::Builder::new().name("memory-guard".into()).spawn(move || loop {
            std::thread::sleep(Duration::from_millis(50));
            if let Some(mb) = resident_mb() {
                if mb > limit {
                    eprintln!(
                        "error: stopped: the process used {mb} MB of memory, more than {limit} MB \
                         (GRAPH_MAX_MEMORY_MB; 0 turns this guard off)"
                    );
                    std::process::abort();
                }
            }
        });
    });
}

/// The process's resident memory in megabytes, where the system says (Linux).
fn resident_mb() -> Option<u64> {
    let s = std::fs::read_to_string("/proc/self/statm").ok()?;
    let pages = s.split_whitespace().nth(1)?.parse::<u64>().ok()?;
    Some(pages * 4096 / (1024 * 1024))
}
