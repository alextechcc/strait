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
//!   input. Every input is listed in its Inputs panel, each with an editor made from the
//!   compiler's description of its set (`InputShape`), and everything that depends on an
//!   input is worked out again when it is given (`/api/tree`).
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
pub use values::{defined_names, included_names, render_nodes};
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

/// The files a program typed here may include, by their paths from the repository's root,
/// where the web REPL's programs are: the examples' libraries, part of the program
/// (`include_str!`), so that no file is read while it runs (`Files::Given`). An `include`
/// here means what it means in `graph!`: the file is a scope of its own (book section 12).
pub const FILES: &[(&str, &str)] = &[
    (
        "crates/graph/examples/units/units.graph",
        include_str!("../../graph/examples/units/units.graph"),
    ),
    (
        "crates/graph/examples/units_book/pace.graph",
        include_str!("../../graph/examples/units_book/pace.graph"),
    ),
    (
        "crates/graph-html/html.graph",
        include_str!("../../graph-html/html.graph"),
    ),
];

/// Which files `include` reads here.
pub fn files() -> Files {
    Files::Given(FILES)
}

/// A REPL of this page: these files loaded first and these statements typed, its
/// `include`s read from `FILES`.
pub fn repl_of(base: &str, typed: Vec<String>) -> Repl {
    Repl::from_parts(base, typed).with_files(files())
}

/// The units case study (book section 11), loaded with "load units": `pace`
/// (`units_book/pace.graph`), which includes the units library (`units/units.graph`).
pub fn units() -> &'static str {
    UNITS
}

/// `units()`.
pub const UNITS: &str = "include \"crates/graph/examples/units_book/pace.graph\";\n";
