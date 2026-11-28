//! Step 10 of the tour, run from Rust: the program is `examples/tour/10_rust.graph` at the
//! root of the repository, and this file gives its exported struct its inputs and reads its
//! outputs, and hands its program on events one event at a time.
//!
//!     cargo run -p graph --example tour_rust
//!
//! What it prints is in `tour_rust.out`, beside this file; `examples/WALKTHROUGH.md`
//! (step 10) explains it in plain words.

graph::graph! {
    include "../../examples/tour/10_rust.graph";
}

/// What `main` prints (`tests/examples.rs` compares it with `tour_rust.out`).
pub fn run() -> String {
    use std::fmt::Write;
    let mut out = String::new();

    // `scale: { a, b, double: a * 2.0, triple: b * 3.0 }`: Rust gives `a` and `b`,
    // and reads `double` and `triple`, each worked out when it is first read.
    let mut scale = Scale::new(ScaleInputs { a: 1.0, b: 1.0 });
    let (double_before, triple_before) = (scale.double(), scale.triple());
    writeln!(out, "a = 1, b = 1: double = {double_before}, triple = {triple_before}").unwrap();

    // Only `double` reads `a`, so only `double` is forgotten and worked out again.
    scale.set_a(4.0);
    let (double, triple) = (scale.double(), scale.triple());
    let (d, t) = (double != double_before, triple != triple_before);
    writeln!(out, "a = 4:        double = {double}, triple = {triple}").unwrap();
    writeln!(
        out,
        "              differs from before: double {d}, triple {t}"
    )
    .unwrap();

    // `counter`: a program on events. `App::new()` makes it (before any click nothing is
    // sent, so there is no `start` to call); each `handle` hands one event into the counter and
    // gives what the program sends outside to the callback: `Shown` after each click.
    let shown = |sent: &[Out]| -> String {
        sent.iter()
            .map(|Out::Shown(s)| format!("count {}, big = {}", s.count, s.big))
            .collect::<Vec<_>>()
            .join("; ")
    };
    let mut app = App::new();
    writeln!(out, "at the start: 0 sent").unwrap();
    for n in [3, 50, 47, 1] {
        // `n` clicks, one event each; what the last sent
        let mut sent = Vec::new();
        for _ in 0..n {
            sent.clear();
            app.handle(In::Counter(Click), &mut |o| sent.push(o));
        }
        writeln!(out, "{n} clicks: {}", shown(&sent)).unwrap();
    }
    out
}

fn main() {
    print!("{}", run());
}
