//! A web REPL for the language (`cargo run -p graph-web -- [address]`): one page. On a wide
//! screen Golden Layout provides dockable panels, tabs, splitters and maximising, with the
//! layout kept in the browser; on a phone the default layout is a single tab stack.
//!
//! - **Notebook**: the REPL of book section 13 as cells that are added, edited later and run
//!   again (`notebook.rs`). The session is the statements of every cell; an expression on its
//!   own shows its value, a value in the library's `Html` as its page. The Examples menu types
//!   the book's examples into cells (`examples.rs`).
//!   Under each cell is its preview: every name it defines with its set. **Runtime** adds
//!   an editor for each input (a name written as a set and nothing more that the program
//!   takes as a value), made from the compiler's description of its set (`InputShape`); a
//!   value given narrows every set that follows from it (`/api/tree`).
//! - **Library**: what the library gives, by group, each with an example to try
//!   (`library.rs`, `/api/library`).
//! - **Visualizer**: the steps left for a name (section 13); a step opens the value it
//!   computes in its cell's preview.
//! - **Rust**: what `graph!` would write for the session's program.
//! - **Notebook files**: the notebooks folder (`files.rs`; `--notebooks DIR`,
//!   `GRAPH_NOTEBOOKS`, else `~/notebooks`), listed, opened as the notebook's cells and
//!   saved as `.notebook` text (`/api/files`, `/api/files/open`, `/api/files/save`).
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
//!   free again at once. A session's jobs go to a child kept warm for it (`--worker --warm`,
//!   one job a line), which keeps the programs it compiled last, so that a value given again
//!   compiles only the program with it; it is ended when it is unused for a while, holds too
//!   much memory or has taken its processor time, and another is started.
//! - `include` is refused: nothing is read from disk but the built-in units library, which
//!   is part of the program itself.
//! - The program's size is capped, and so are the compiles running at once, the sessions
//!   (in all, and for each client), and, in `main.rs`, the connections and how long one
//!   request may take to arrive.
//! - A session is made only when something is sent that changes it; its requests are
//!   answered one at a time.
//! - A request is read from bytes; nothing it holds makes the server panic.

pub mod assistant;
pub mod book;
pub mod definition;
pub mod docs;
pub mod examples;
pub mod files;
pub mod library;
pub mod live;
pub mod notebook;

// the server, by what each part does
mod cancel;
mod flow;
mod http;
mod inspect;
mod routes;
mod runner;
mod session;
mod tools;
mod ui;
mod values;
mod worker;

pub use http::{form, parse_request, Request, Response};
pub use routes::{PAGE, VENDOR};
pub use runner::RunnerLimits;
pub use session::{App, Limits};
pub use values::{defined_names, included_names};
pub use live::page_main;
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
    (
        "crates/graph-html/htmx.graph",
        include_str!("../../graph-html/htmx.graph"),
    ),
    (
        "crates/graph-html/notebook.graph",
        include_str!("../../graph-html/notebook.graph"),
    ),
    (
        "crates/graph/examples/components/card.graph",
        include_str!("../../graph/examples/components/card.graph"),
    ),
];

/// The last part of a file's path: its name, which is its tab's name (`units.graph`).
pub fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// A program's text with each `include "path"` naming the file by its name alone: the tab
/// it is (`include "../units/units.graph";` is `include "units.graph";`).
pub fn includes_by_name(text: &str) -> String {
    let mut out = String::new();
    for line in text.split_inclusive('\n') {
        let t = line.trim_start();
        match t.strip_prefix("include \"").and_then(|r| r.split_once('"')) {
            Some((path, after)) => {
                out.push_str(&line[..line.len() - t.len()]);
                out.push_str(&format!("include \"{}\"{after}", file_name(path)));
            }
            None => out.push_str(line),
        }
    }
    out
}

/// The files `include` reads here: the notebook's tabs (set in a worker, from its job), then
/// each bundled file by its name (its own includes by name too), then by its path. A warm
/// worker does many jobs, so the tabs are those given last (with the tabs they are made from).
type AllFiles = (Vec<(String, String)>, &'static [(&'static str, &'static str)]);
static ALL_FILES: Mutex<Option<AllFiles>> = Mutex::new(None);

fn leak(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

fn files_with(tabs: &[(String, String)]) -> &'static [(&'static str, &'static str)] {
    let mut all: Vec<(&'static str, &'static str)> = Vec::new();
    for (name, text) in tabs {
        all.push((leak(name), leak(text)));
    }
    for (path, text) in FILES {
        all.push((file_name(path), leak(&includes_by_name(text))));
    }
    all.extend_from_slice(FILES);
    Box::leak(all.into_boxed_slice())
}

/// Sets the notebook's tabs as files `include` reads, by their names: in a worker, before
/// each job (the files are made again only when the tabs changed).
pub(crate) fn set_tabs(tabs: &[(String, String)]) {
    let mut all = lock(&ALL_FILES);
    if all.as_ref().is_some_and(|(t, _)| t == tabs) {
        return;
    }
    *all = Some((tabs.to_vec(), files_with(tabs)));
}

/// The text of a file `include` reads here, by its name or path.
pub fn file_text(name: &str) -> Option<&'static str> {
    all_files().iter().find(|(n, _)| *n == name).map(|(_, t)| *t)
}

pub(crate) fn all_files() -> &'static [(&'static str, &'static str)] {
    lock(&ALL_FILES).get_or_insert_with(|| (Vec::new(), files_with(&[]))).1
}

/// Which files `include` reads here.
pub fn files() -> Files {
    Files::Given(all_files())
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
