//! Target for `pace` (book section 11, `crates/graph/examples/units_book/units.graph`).
//!
//! Units, dimensions and the choice of `Quantity.div` are all known when compiling, so what
//! runs is one `f64` division. Every function is `const`: a pace known when compiling is
//! worked out by Rust in a `const` block, the same code.
//!
//! The struct's items are in a private module named as the program names the struct
//! (`mod pace`), re-exported (README, "Where the items go"). The division is one
//! operation, so it is written where it is worked out, in `new` and in `settle`, with no
//! helper `fn` for it.

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

use crate::graph_runtime; // see targets.rs

pub use pace::{Pace, PaceInputs, PaceOutputs, PaceSettled};

mod pace {
    use super::graph_runtime; // see targets.rs
    use core::convert::Infallible;

    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct PaceInputs {
        pub distance_amount: f64,
        pub taken_amount: f64,
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct PaceOutputs {
        pub speed_amount: f64,
    }

    #[derive(Clone, Debug)]
    pub struct Pace {
        distance_amount: f64,
        taken_amount: f64,
        speed_amount: f64,
        stale: bool,
        speed_amount_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct PaceSettled<'a> {
        g: &'a Pace,
    }

    impl Pace {
        /// `speed.amount` is `distance.amount / taken.amount`: km / h, both amounts already
        /// in the units of the result.
        #[must_use]
        pub const fn new(inputs: PaceInputs) -> Self {
            let PaceInputs { distance_amount, taken_amount } = inputs;
            Self {
                distance_amount,
                taken_amount,
                speed_amount: distance_amount / taken_amount,
                stale: false,
                speed_amount_changed: false,
            }
        }

        /// Sets `distance_amount`; the next `settle` reports what it reaches.
        pub const fn set_distance_amount(&mut self, v: f64) {
            if self.distance_amount.to_bits() != v.to_bits() {
                self.distance_amount = v;
                self.stale = true;
            }
        }

        /// Sets `taken_amount`; the next `settle` reports what it reaches.
        pub const fn set_taken_amount(&mut self, v: f64) {
            if self.taken_amount.to_bits() != v.to_bits() {
                self.taken_amount = v;
                self.stale = true;
            }
        }

        /// Would `settle` do any work?
        pub const fn is_stale(&self) -> bool {
            self.stale
        }

        /// Brings every output up to date with the inputs given since the last settle.
        pub const fn settle(&mut self) -> PaceSettled<'_> {
            self.speed_amount_changed = false;
            if self.stale {
                let v = self.distance_amount / self.taken_amount;
                self.speed_amount_changed = v.to_bits() != self.speed_amount.to_bits();
                self.speed_amount = v;
                self.stale = false;
            }
            PaceSettled { g: self }
        }

        /// The outputs of the last settle.
        pub const fn settled(&self) -> PaceSettled<'_> {
            PaceSettled { g: self }
        }
    }

    impl PaceSettled<'_> {
        pub const fn speed_amount(self) -> f64 {
            self.g.speed_amount
        }
        /// Whether `speed_amount` changed in the last settle.
        pub const fn speed_amount_changed(self) -> bool {
            self.g.speed_amount_changed
        }
        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(self) -> PaceOutputs {
            PaceOutputs { speed_amount: self.g.speed_amount }
        }
    }

    graph_runtime::impl_graph!(Pace, PaceInputs, PaceOutputs, PaceSettled, Infallible, ok, Infallible, ok, view);
}

// ---------------------------------------------------------------- the scenarios

/// `examples/units_book.rs`.
#[test]
fn pace_runs_the_units_book_example() {
    let mut pace = Pace::new(PaceInputs { distance_amount: 12.5, taken_amount: 0.25 });
    assert_eq!(pace.settle().speed_amount(), 50.0);
    pace.set_taken_amount(0.5);
    {
        let s = pace.settle();
        assert_eq!(s.speed_amount(), 25.0);
        assert!(s.speed_amount_changed());
    }
    pace.set_distance_amount(42.195);
    pace.set_taken_amount(2.0);
    assert_eq!(pace.settle().speed_amount(), 42.195 / 2.0);
    // nothing given: nothing changes
    assert!(!pace.is_stale());
    assert!(!pace.settle().speed_amount_changed());
}

#[test]
fn pace_is_const_capable() {
    const SPEED: f64 = {
        let mut p = Pace::new(PaceInputs { distance_amount: 10.0, taken_amount: 0.5 });
        p.set_taken_amount(0.25);
        p.settle().speed_amount()
    };
    assert_eq!(SPEED, 40.0);
}

#[test]
fn pace_through_the_graph_trait() {
    use graph_runtime::Graph;
    let out = Pace::eval(PaceInputs { distance_amount: 3.0, taken_amount: 1.5 }).unwrap();
    assert_eq!(out.speed_amount, 2.0);
}
