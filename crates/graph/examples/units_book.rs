//! The units case study of `Language.md` section 11, run from Rust.
//!
//! The program is `units_book/units.graph`, in the book's notation, included (section 12).
//!
//! Rust gives `pace` two `f64`s, `distance.amount` and `taken.amount`, and reads the amount
//! of `speed`. Its unit (km/h) and its dimensions are known to the compiler, so nothing
//! about them is stored or checked as the program runs: what runs is one division.
//!
//! Run it with `cargo run -p graph --example units_book`.

graph::graph! {
    include "examples/units_book/units.graph";
}

fn main() {
    let mut pace = Pace::new(PaceInputs { distance_amount: 12.5, taken_amount: 0.25 });
    println!("12.5 km in 0.25 h: {} km/h", pace.settle().speed_amount());
    pace.set_taken_amount(0.5);
    println!("12.5 km in 0.5 h: {} km/h", pace.settle().speed_amount());
    pace.set_distance_amount(42.195);
    pace.set_taken_amount(2.0);
    println!("a marathon in 2 h: {} km/h", pace.settle().speed_amount());
}
