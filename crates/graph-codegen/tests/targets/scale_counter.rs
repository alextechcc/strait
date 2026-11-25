//! Targets for book section 12's `scale`, and for kept state: `acc` (the `counter`-like
//! struct of `crates/graph/tests/book_rust.rs`; the book's own `counter` is on hold,
//! `OPEN_QUESTIONS.md` #11).
//!
//! ```text
//! scale: { a: Float64, b: Float64, double: a * 2.0, triple: b * 3.0 };
//! acc:   { step: Int32, total: Int64, grown: total + step,
//!          next: { total: Int64 & match grown { t & Int64 => t, _ => 0 } },
//!          big: next.total > 5 };
//! ```
//!
//! Each output of both is one or two machine operations on the inputs, cheaper than the
//! test of a cell, so no output has a cell: each getter works its output out from the
//! inputs when read (a `const fn`), and a struct is its inputs alone. `update` then has
//! nothing to forget.
//!
//! `acc`'s `total` is kept: Rust gives its first value with the inputs, and `step()` moves to
//! the next instant, where `total` is what `next.total` is now. The output `total` is
//! `next.total`, the value the next instant starts from; the kept value of this instant is
//! `inputs().total`. `update` changing `total` sets it, as if given anew.

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]


pub use acc::{Acc, AccInputs, AccOutputs};
pub use scale::{Scale, ScaleInputs, ScaleOutputs};

// ================================================================ scale

mod scale {
    use core::convert::Infallible;

    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct ScaleInputs {
        pub a: f64,
        pub b: f64,
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct ScaleOutputs {
        pub double: f64,
        pub triple: f64,
    }

    /// `scale`: its inputs. Each output is one multiplication, worked out when read.
    #[derive(Clone, Debug)]
    pub struct Scale {
        inputs: ScaleInputs,
    }

    impl Scale {
        #[must_use]
        pub const fn new(inputs: ScaleInputs) -> Self {
            Self { inputs }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &ScaleInputs {
            &self.inputs
        }

        /// Changes the inputs at once (nothing is kept to forget, nothing can be refused).
        pub fn update(&mut self, f: impl FnOnce(&mut ScaleInputs)) {
            f(&mut self.inputs);
        }

        /// `update(|i| i.a = v)`.
        pub fn set_a(&mut self, v: f64) {
            self.update(|i| i.a = v);
        }

        /// `update(|i| i.b = v)`.
        pub fn set_b(&mut self, v: f64) {
            self.update(|i| i.b = v);
        }

        /// `a * 2.0`: one operation, not worth a cell.
        pub const fn double(&self) -> f64 {
            self.inputs.a * 2.0
        }

        /// `b * 3.0`: one operation, not worth a cell.
        pub const fn triple(&self) -> f64 {
            self.inputs.b * 3.0
        }

        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(&self) -> ScaleOutputs {
            ScaleOutputs { double: self.double(), triple: self.triple() }
        }
    }

    graph_runtime::impl_graph!(Scale, ScaleInputs, ScaleOutputs, Infallible, ok);
}

// ================================================================ acc: kept state

mod acc {
    use core::convert::Infallible;

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct AccInputs {
        pub total: i64,
        pub step: i32,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct AccOutputs {
        pub total: i64,
        pub big: bool,
        pub grown: i128,
    }

    /// `acc`: its inputs, `total` the kept value of this instant. Each output is an
    /// operation or two, worked out when read.
    #[derive(Clone, Debug)]
    pub struct Acc {
        inputs: AccInputs,
    }

    impl Acc {
        #[must_use]
        pub const fn new(inputs: AccInputs) -> Self {
            Self { inputs }
        }

        /// The inputs the outputs are worked out from: `total` is the kept value of this
        /// instant.
        pub const fn inputs(&self) -> &AccInputs {
            &self.inputs
        }

        /// Changes the inputs at once; a `total` changed here is the kept value, as if given
        /// anew (nothing is kept to forget, nothing can be refused).
        pub fn update(&mut self, f: impl FnOnce(&mut AccInputs)) {
            f(&mut self.inputs);
        }

        /// `update(|i| i.step = v)`.
        pub fn set_step(&mut self, v: i32) {
            self.update(|i| i.step = v);
        }

        /// The next instant: the kept `total` becomes what `next.total` is now.
        pub const fn step(&mut self) {
            self.inputs.total = self.total();
        }

        /// `total + step`, an `Int`: an `i64` plus an `i32` always fits an `i128`, so it is
        /// exact.
        pub const fn grown(&self) -> i128 {
            self.inputs.total as i128 + self.inputs.step as i128
        }

        /// `next.total`: `grown` when it is an `Int64`, else 0 (what the next instant's
        /// `total` is).
        pub const fn total(&self) -> i64 {
            match self.inputs.total.checked_add(self.inputs.step as i64) {
                Some(t) => t,
                None => 0,
            }
        }

        /// `next.total > 5`.
        pub const fn big(&self) -> bool {
            self.total() > 5
        }

        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(&self) -> AccOutputs {
            AccOutputs { total: self.total(), big: self.big(), grown: self.grown() }
        }
    }

    graph_runtime::impl_graph!(Acc, AccInputs, AccOutputs, Infallible, ok);
}

// ---------------------------------------------------------------- the scenarios

/// `book_rust.rs`, `scale_runs_and_recomputes_only_what_changed` (the book's example).
#[test]
fn scale_runs_and_gives_what_its_inputs_say() {
    let mut g = Scale::new(ScaleInputs { a: 1.0, b: 1.0 });
    assert_eq!(g.double(), 2.0);
    assert_eq!(g.triple(), 3.0);
    g.set_a(4.0);
    assert_eq!((g.double(), g.triple()), (8.0, 3.0));
    g.set_b(5.0);
    g.set_b(1.0);
    assert_eq!(g.to_outputs(), ScaleOutputs { double: 8.0, triple: 3.0 });
}

/// `book_rust.rs`, `kept_fields_are_what_next_said_at_the_settle_before`.
#[test]
fn kept_fields_are_what_next_said_at_the_instant_before() {
    let mut g = Acc::new(AccInputs { step: 2, total: 1 });
    assert_eq!(g.inputs().total, 1);
    assert_eq!(g.total(), 3); // next.total
    assert!(!g.big());
    g.step();
    assert_eq!(g.inputs().total, 3);
    assert_eq!(g.total(), 5);
    g.step();
    g.set_step(10);
    assert_eq!(g.total(), 15);
    assert!(g.big());
}

#[test]
fn a_total_out_of_int64_goes_back_to_zero_and_grown_stays_exact() {
    let mut g = Acc::new(AccInputs { step: 1, total: i64::MAX });
    assert_eq!(g.grown(), i64::MAX as i128 + 1);
    assert_eq!(g.total(), 0);
    g.step();
    assert_eq!(g.inputs().total, 0);
    // from 0: 1, 2, ...
    assert_eq!(g.total(), 1);
    g.step();
    assert_eq!(g.total(), 2);
}

#[test]
fn kept_state_is_const_capable() {
    const AFTER_THREE: i64 = {
        let mut g = Acc::new(AccInputs { step: 2, total: 0 });
        g.step();
        g.step();
        g.total()
    };
    assert_eq!(AFTER_THREE, 6);
    const DOUBLE: f64 = Scale::new(ScaleInputs { a: 2.5, b: 1.0 }).double();
    assert_eq!(DOUBLE, 5.0);
}

#[test]
fn an_update_gives_several_inputs_and_the_kept_value_anew() {
    let mut g = Scale::new(ScaleInputs { a: 1.0, b: 1.0 });
    g.update(|i| {
        i.a = 0.1;
        i.b = 0.1;
    });
    assert_eq!(*g.inputs(), ScaleInputs { a: 0.1, b: 0.1 });
    assert_eq!(g.triple(), 0.1 * 3.0);

    let mut a = Acc::new(AccInputs { step: 2, total: 1 });
    a.step();
    assert_eq!(*a.inputs(), AccInputs { total: 3, step: 2 });
    // the kept value given anew, with a new step: this instant starts from it
    a.update(|i| {
        i.total = 100;
        i.step = -1;
    });
    assert_eq!(a.total(), 99);
    a.step();
    assert_eq!(a.total(), 98);
    use graph_runtime::Graph;
    assert_eq!(Acc::eval(AccInputs { total: 4, step: 2 }).unwrap(), AccOutputs { total: 6, big: true, grown: 6 });
}
