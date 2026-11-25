//! Step 10 of the tour, run from Rust: the program is `examples/tour/10_rust.graph` at the
//! root of the repository, and this file gives its two exported structs their inputs and
//! reads their outputs.
//!
//!     cargo run -p graph --example tour_rust
//!
//! What it prints is in `tour_rust.out`, beside this file; `examples/WALKTHROUGH.md`
//! (step 10) explains it in plain words.

use graph::graph_std::VecList;

graph::graph! {
    include "../../examples/tour/10_rust.graph";
}

/// What `main` prints (`tests/examples.rs` compares it with `tour_rust.out`).
pub fn run() -> String {
    use std::fmt::Write;
    let mut out = String::new();

    // `scale: { a, b, double: a * 2.0, triple: b * 3.0 }`: Rust gives `a` and `b`,
    // and reads `double` and `triple` after `settle`.
    let mut scale = Scale::new(ScaleInputs { a: 1.0, b: 1.0 });
    let s = scale.settle();
    let (double, triple) = (s.double(), s.triple());
    writeln!(out, "a = 1, b = 1: double = {double}, triple = {triple}").unwrap();

    // Only `double` reads `a`, so only `double` is worked out again.
    scale.set_a(4.0);
    let s = scale.settle();
    let (double, triple) = (s.double(), s.triple());
    let (d, t) = (s.double_changed(), s.triple_changed());
    writeln!(out, "a = 4:        double = {double}, triple = {triple}").unwrap();
    writeln!(
        out,
        "              worked out again: double {d}, triple {t}"
    )
    .unwrap();

    // `counter`: Rust gives the first `count`, and after that only the clicks. The first
    // count is tested like any input: `count` is `in 0..=99`, a set narrower than `i32`, so
    // it is a type of its own, `Count`, that only `Count::new` makes. 500 is refused there,
    // with the reason (`Count::REFUSAL`, where `count` is said); `Counter::new` has nothing
    // left to test.
    let why = Count::new(500).err().map(|e| e == Count::REFUSAL);
    writeln!(out, "a first count of 500: refused as out of range: {why:?}").unwrap();
    // 95 is in the set. `count()` is the count after the clicks: what `next` wrote.
    let mut counter = Counter::new(CounterInputs {
        count: Count::new(95).expect("95 is in 0..=99"),
        clicks: VecList::from(vec![]),
    });
    for clicks in [vec![1, 1, 1], vec![], vec![1, 1, 1, 1]] {
        let n = clicks.len();
        counter.set_clicks(VecList::from(clicks));
        let s = counter.settle();
        let (count, big) = (s.count(), s.big());
        writeln!(out, "{n} clicks: the count is now {count}, big = {big}").unwrap();
    }
    out
}

fn main() {
    print!("{}", run());
}
