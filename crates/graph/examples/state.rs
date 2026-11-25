//! A counter with "+1" and "reset", once for each way `graph-html` keeps state
//! (`examples/state/*.graph`): its own fields, its own model, one model for the page, and a
//! log of events. Each is mounted in a `graph_html::App` and clicked +1, +1, reset, +1, as a
//! browser would click it; the page is printed after each click, with the ops a browser is
//! sent.
//!
//!     cargo run -p graph --example state
//!
//! What it prints is in `state.out`. At the end, the local counter's `update` runs as Rust
//! that `graph!` generated, with no evaluator, and agrees with the runtime.

use graph_html::app::{App, Event};
use graph_html::patch::OpsJson;
use std::fmt::Write;
use std::path::PathBuf;

// The same counter's `update`, as a Rust type that `graph!` makes: the reducer's step is a
// struct Rust runs (book section 12), so a host could keep the model itself.
graph::graph! {
    Count: in 0..=999;
    tag Inc;
    tag Reset;
    step: { was: Count, message: Inc | Reset,
            now: Count: match message { Inc => [was + 1, 999].min, Reset => 0 } };
    export step;
}

fn example(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/state").join(format!("{name}.graph"))
}

/// What `main` prints (`tests/examples.rs` compares it with `state.out`).
pub fn run() -> String {
    let mut out = String::new();
    for style in ["fields", "reducer_local", "reducer_global", "event_log"] {
        let mut app = App::from_file(example(style), "page").unwrap_or_else(|e| panic!("{style}: {e}"));
        writeln!(out, "== {style}").unwrap();
        writeln!(out, "  page:    {}", app.html()).unwrap();
        for click in ["a/inc", "a/inc", "a/reset", "a/inc"] {
            let ops = app.handle(&Event::click(click)).unwrap_or_else(|e| panic!("{style}: {e}"));
            writeln!(out, "  {click:<8} {}", OpsJson(&ops)).unwrap();
        }
        writeln!(out, "  page:    {}", app.html()).unwrap();
        let kept = if style == "reducer_global" { "" } else { "a" };
        writeln!(out, "  kept:    {:?}", app.state(kept).unwrap()).unwrap();
    }
    // the reducer's step as generated Rust: +1, +1, reset, +1 from 0
    // `Count` is narrower than `i32`, so it is a type of its own: `was` is given as one and
    // `now` comes back as one, and `step` has nothing left to test
    let mut model = Count::new(0).expect("a count");
    for message in [StepMessage::Inc, StepMessage::Inc, StepMessage::Reset, StepMessage::Inc] {
        let mut s = Step::new(StepInputs { was: model, message });
        model = s.settle().now();
    }
    let model = model.get();
    writeln!(out, "== the same run through `step`, as Rust `graph!` generated: {model}").unwrap();
    out
}

fn main() {
    print!("{}", run());
}
