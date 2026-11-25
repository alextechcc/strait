//! The units case study of the book (`book/src/units`), run from Rust.
//!
//! The program is `units_book/pace.graph`, in the book's notation, included (section 12); it
//! includes the units library, `units/units.graph`.
//!
//! Rust gives `pace` two `f64`s, `distance.amount` and `taken.amount`, and reads the amount
//! of `speed`. Its unit (km/h) and its dimensions are known to the compiler, so nothing
//! about them is stored or checked as the program runs: what runs is one division.
//!
//! Run it with `cargo run -p graph --example units_book`. What it prints is in
//! `units_book.out`; `examples/WALKTHROUGH.md` ("Units") explains it in plain words.

graph::graph! {
    include "examples/units_book/pace.graph";
}

/// What `main` prints (`tests/examples.rs` compares it with `units_book.out`).
pub fn run() -> String {
    use std::fmt::Write;
    let mut out = String::new();
    let mut pace = Pace::new(PaceInputs { distance_amount: 12.5, taken_amount: 0.25 });
    writeln!(out, "12.5 km in 0.25 h: {} km/h", pace.speed().amount).unwrap();
    pace.set_taken_amount(0.5);
    writeln!(out, "12.5 km in 0.5 h: {} km/h", pace.speed().amount).unwrap();
    // two inputs at once: one change, `speed` forgotten once
    pace.update(|i| {
        i.distance_amount = 42.195;
        i.taken_amount = 2.0;
    });
    writeln!(out, "a marathon in 2 h: {} km/h", pace.speed().amount).unwrap();
    out
}

fn main() {
    print!("{}", run());
}
