//! Hand-written targets for the code `graph!` generates: what a good Rust programmer would
//! write for each program, with the same public API as the generated code and the same
//! scenarios as its tests. See `targets/README.md`.

// the public API, as generated, is more than the scenarios use
#![allow(dead_code)]

// ---- graph-std and graph-runtime, without a dependency on them (see `targets/support.rs`)

extern crate alloc;

#[path = "targets/support.rs"]
mod support;

use support::{graph_runtime, graph_std};
// graph-std's files name these as `crate::…`
#[allow(unused_imports)]
use graph_std::{tag, FromKnown, Known, ListParts, ListStore, ListView, SliceView, Store};

// ---- the targets

#[path = "targets/pace.rs"]
mod pace;

#[path = "targets/step_run.rs"]
mod step_run;

#[path = "targets/monitor.rs"]
mod monitor;

#[path = "targets/page.rs"]
mod page;

#[path = "targets/scale_counter.rs"]
mod scale_counter;

#[path = "targets/clamp.rs"]
mod clamp;
