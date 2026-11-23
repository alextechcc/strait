//! Hand-written targets for the code `graph!` generates: what a good Rust programmer would
//! write for each program, with the same public API as the generated code and the same
//! scenarios as its tests. See `targets/README.md`.

// the public API, as generated, is more than the scenarios use
#![allow(dead_code)]

// ---- the targets

#[path = "targets/pace.rs"]
mod pace;

#[path = "targets/step_run.rs"]
mod step_run;

#[path = "targets/monitor.rs"]
mod monitor;

#[path = "targets/page.rs"]
mod page;

#[path = "targets/card.rs"]
mod card;

#[path = "targets/scale_counter.rs"]
mod scale_counter;

#[path = "targets/clamp.rs"]
mod clamp;

#[path = "targets/lists.rs"]
mod lists;

#[path = "targets/choices.rs"]
mod choices;

#[path = "targets/shares.rs"]
mod shares;
