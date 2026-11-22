//! A web REPL for the language (`cargo run -p graph-web -- [address]`): one page. On a wide
//! screen Golden Layout provides dockable panels, tabs, splitters and maximising, with the
//! layout kept in the browser; on a phone the default layout is a single tab stack.
//!
//! - **Notebook**: the REPL of book section 13 as cells that are added, edited later and run
//!   again (`notebook.rs`). The session is the statements of every cell; an expression on its
//!   own shows its value, a value in the library's `Html` as its page. The Examples menu types
//!   the book's examples into cells (`examples.rs`).
//!   Its **Values** view shows the same program resolved: every name as a tree of values
//!   written in the language; a field nothing decides (or a name that is still a set) is an
//!   input, edited in place, and everything that depends on it is worked out again
//!   (`/api/tree`).
//! - **Library**: what the library gives, by group, each with an example to try
//!   (`library.rs`, `/api/library`).
//! - **Visualizer**: the steps left for a name (section 13); a step opens the value it
//!   computes in the Values view.
//! - **Rust**: what `graph!` would write for the session's program.
//! - **Show definition** (Ctrl/Cmd+click, Alt+Enter, or a cell's `def` button): where the
//!   word at a place of a cell is defined, found by the compiler (`definition.rs`,
//!   `/api/definition`).
//!
//! Everything here is testable without a socket: [`App::handle`] takes a [`Request`] and
//! gives a [`Response`]; `main.rs` only moves bytes.
//!
//! What a visitor may cost is bounded:
//! - Each compile runs in a child process (this same program, `graph-web --worker`), the job
//!   piped in and the answer read out, with a memory limit and a time limit: a compile that
//!   aborts, runs out of memory or stack, or never ends kills only the child, and its slot is
//!   free again at once.
//! - `include` is refused: nothing is read from disk but the built-in units library, which
//!   is part of the program itself.
//! - The program's size is capped, and so are the compiles running at once, the sessions
//!   (in all, and for each client), and, in `main.rs`, the connections and how long one
//!   request may take to arrive.
//! - A session is made only when something is sent that changes it; its requests are
//!   answered one at a time.
//! - A request is read from bytes; nothing it holds makes the server panic.

pub mod assistant;
pub mod definition;
pub mod examples;
pub mod library;
pub mod notebook;

// the server, by what each part does
mod http;
mod routes;
mod session;
mod values;
mod worker;

pub use http::{form, parse_request, Request, Response};
pub use routes::{PAGE, VENDOR};
pub use session::{App, Limits};
pub use values::{defined_names, render_nodes};
pub use worker::worker_main;
#[allow(unused_imports)]
use {http::*, routes::*, session::*, values::*, worker::*};

use graph_compiler::book::include::Files;
use graph_repl::repl::Repl;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// The units case study (book section 11), loaded with "load units": the units library
/// (`crates/graph/examples/units/units.graph`), then `pace` (`units_book/pace.graph`) with its
/// `include` line taken out, since the library it names is already written above it. The
/// REPL here reads no files, so the two are joined into one text.
pub fn units() -> &'static str {
    static UNITS: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    UNITS.get_or_init(|| {
        join_included(
            include_str!("../../graph/examples/units/units.graph"),
            include_str!("../../graph/examples/units_book/pace.graph"),
            "../units/units.graph",
        )
    })
}

/// `library`, then `program` with its line `include "<name>";` taken out: the program as one
/// text with no `include`, for a REPL that reads no files.
pub fn join_included(library: &str, program: &str, name: &str) -> String {
    let line = format!("include \"{name}\";");
    let rest: Vec<&str> = program.lines().filter(|l| l.trim() != line).collect();
    format!("{library}\n{}\n", rest.join("\n"))
}
