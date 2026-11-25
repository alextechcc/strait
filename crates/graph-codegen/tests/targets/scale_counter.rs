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
//! Both are a few machine operations. `scale` reduces each input at the door (its setters
//! do the multiplication), so it has no `stale` flag; `acc` works out every output when
//! anything changed and compares each with its old value for `…_changed`: a dirty bit per
//! output would cost as much as the operation it saves. Every output is `Copy`, so each
//! struct keeps its outputs as one `…Outputs` value. All `const`.
//!
//! `to_inputs` gives the inputs the next settle works from: `scale` keeps `a` and `b` as
//! given beside what it reads of them (`b * 3.0` cannot be read back into `b`), and `acc`'s
//! `total` is the kept value the next settle reads. `update` changing `total` sets that
//! value, as if given anew.

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]


pub use acc::{Acc, AccInputs, AccOutputs, AccSettled};
pub use scale::{Scale, ScaleInputs, ScaleOutputs, ScaleSettled};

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

    /// `scale`, with each input reduced by its setter.
    ///
    /// `a` is read only through `double` and `b` only through `triple`, so each setter
    /// reduces its input (README rule 1). `next` is the outputs of the inputs given last,
    /// `out` what the last settle reported; the struct is stale exactly when they differ.
    #[derive(Clone, Debug)]
    pub struct Scale {
        a: f64,
        b: f64,
        next: ScaleOutputs,
        out: ScaleOutputs,
        double_changed: bool,
        triple_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct ScaleSettled<'a> {
        g: &'a Scale,
    }

    const fn same(a: f64, b: f64) -> bool {
        a.to_bits() == b.to_bits()
    }

    impl Scale {
        #[must_use]
        pub const fn new(inputs: ScaleInputs) -> Self {
            let out = ScaleOutputs { double: inputs.a * 2.0, triple: inputs.b * 3.0 };
            Self { a: inputs.a, b: inputs.b, next: out, out, double_changed: false, triple_changed: false }
        }

        /// The inputs the next `settle` works from.
        pub const fn to_inputs(&self) -> ScaleInputs {
            ScaleInputs { a: self.a, b: self.b }
        }

        /// Changes several inputs at once, each as its setter would.
        pub fn update(&mut self, f: impl FnOnce(&mut ScaleInputs)) {
            let mut next = self.to_inputs();
            f(&mut next);
            self.set_a(next.a);
            self.set_b(next.b);
        }

        /// Sets `a`; the next `settle` reports what it reaches.
        pub const fn set_a(&mut self, v: f64) {
            self.a = v;
            self.next.double = v * 2.0;
        }

        /// Sets `b`; the next `settle` reports what it reaches.
        pub const fn set_b(&mut self, v: f64) {
            self.b = v;
            self.next.triple = v * 3.0;
        }

        /// Would `settle` do any work?
        pub const fn is_stale(&self) -> bool {
            !same(self.next.double, self.out.double) || !same(self.next.triple, self.out.triple)
        }

        /// Brings every output up to date with the inputs given since the last settle.
        pub const fn settle(&mut self) -> ScaleSettled<'_> {
            self.double_changed = !same(self.next.double, self.out.double);
            self.triple_changed = !same(self.next.triple, self.out.triple);
            self.out = self.next;
            ScaleSettled { g: self }
        }

        /// The outputs of the last settle.
        pub const fn settled(&self) -> ScaleSettled<'_> {
            ScaleSettled { g: self }
        }
    }

    impl ScaleSettled<'_> {
        pub const fn double(self) -> f64 {
            self.g.out.double
        }
        /// Whether `double` changed in the last settle.
        pub const fn double_changed(self) -> bool {
            self.g.double_changed
        }
        pub const fn triple(self) -> f64 {
            self.g.out.triple
        }
        /// Whether `triple` changed in the last settle.
        pub const fn triple_changed(self) -> bool {
            self.g.triple_changed
        }
        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(self) -> ScaleOutputs {
            self.g.out
        }
    }

    graph_runtime::impl_graph!(Scale, ScaleInputs, ScaleOutputs, ScaleSettled, Infallible, ok, Infallible, ok, view);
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

    /// The outputs are all `Copy`, so they are kept as one `AccOutputs`: worked out by one
    /// `const fn`, and `to_outputs` is a copy.
    #[derive(Clone, Debug)]
    pub struct Acc {
        step: i32,
        /// The kept field `total`: what this settle starts from.
        kept_total: i64,
        /// Whether the next settle takes `next.total` as its `total`: false until the first
        /// settle, which reports what `new` worked out from the `total` Rust gave.
        carry: bool,
        out: AccOutputs,
        stale: bool,
        grown_changed: bool,
        total_changed: bool,
        big_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct AccSettled<'a> {
        g: &'a Acc,
    }

    /// Every output of `total` and `step`. `grown` is an `Int`: an `i64` plus an `i32` always
    /// fits an `i128`, so it is exact. `next.total` is `grown` when it is an `Int64`, else 0.
    const fn outputs(total: i64, step: i32) -> AccOutputs {
        let next_total = match total.checked_add(step as i64) {
            Some(t) => t,
            None => 0,
        };
        AccOutputs { total: next_total, big: next_total > 5, grown: total as i128 + step as i128 }
    }

    impl Acc {
        #[must_use]
        pub const fn new(inputs: AccInputs) -> Self {
            let AccInputs { total, step } = inputs;
            Self {
                step,
                kept_total: total,
                carry: false,
                out: outputs(total, step),
                stale: false,
                grown_changed: false,
                total_changed: false,
                big_changed: false,
            }
        }

        /// The kept field's value at the next settle.
        pub const fn total(&self) -> i64 {
            if self.carry { self.out.total } else { self.kept_total }
        }

        /// The inputs the next `settle` works from: `total` is the kept value it reads.
        pub const fn to_inputs(&self) -> AccInputs {
            AccInputs { total: self.total(), step: self.step }
        }

        /// Changes several inputs at once, each as its setter would; a `total` changed here
        /// is the kept value the next settle reads, as if given anew.
        pub fn update(&mut self, f: impl FnOnce(&mut AccInputs)) {
            let mut next = self.to_inputs();
            f(&mut next);
            self.put_total(next.total);
            self.set_step(next.step);
        }

        /// `total` given anew: the next settle starts from it.
        const fn put_total(&mut self, v: i64) {
            if self.total() != v {
                self.kept_total = v;
                self.carry = false;
                self.stale = true;
            }
        }

        /// Sets `step`; the next `settle` reports what it reaches.
        pub const fn set_step(&mut self, v: i32) {
            if self.step != v {
                self.step = v;
                self.stale = true;
            }
        }

        /// Would `settle` do any work?
        pub const fn is_stale(&self) -> bool {
            self.stale || self.total() != self.kept_total
        }

        /// Brings every output up to date with the inputs given since the last settle.
        pub const fn settle(&mut self) -> AccSettled<'_> {
            (self.grown_changed, self.total_changed, self.big_changed) = (false, false, false);
            if self.is_stale() {
                self.kept_total = self.total();
                let (a, b) = (self.out, outputs(self.kept_total, self.step));
                self.grown_changed = a.grown != b.grown;
                self.total_changed = a.total != b.total;
                self.big_changed = a.big != b.big;
                self.out = b;
                self.stale = false;
            }
            self.carry = true;
            AccSettled { g: self }
        }

        /// The outputs of the last settle.
        pub const fn settled(&self) -> AccSettled<'_> {
            AccSettled { g: self }
        }
    }

    impl AccSettled<'_> {
        /// `next.total`
        pub const fn total(self) -> i64 {
            self.g.out.total
        }
        /// Whether `total` changed in the last settle.
        pub const fn total_changed(self) -> bool {
            self.g.total_changed
        }
        pub const fn big(self) -> bool {
            self.g.out.big
        }
        /// Whether `big` changed in the last settle.
        pub const fn big_changed(self) -> bool {
            self.g.big_changed
        }
        pub const fn grown(self) -> i128 {
            self.g.out.grown
        }
        /// Whether `grown` changed in the last settle.
        pub const fn grown_changed(self) -> bool {
            self.g.grown_changed
        }
        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(self) -> AccOutputs {
            self.g.out
        }
    }

    graph_runtime::impl_graph!(Acc, AccInputs, AccOutputs, AccSettled, Infallible, ok, Infallible, ok, view);
}

// ---------------------------------------------------------------- the scenarios

/// `book_rust.rs`, `scale_runs_and_recomputes_only_what_changed` (the book's example).
#[test]
fn scale_runs_and_reports_only_what_changed() {
    let mut g = Scale::new(ScaleInputs { a: 1.0, b: 1.0 });
    {
        let s = g.settle();
        assert_eq!(s.double(), 2.0);
        assert_eq!(s.triple(), 3.0);
    }
    g.set_a(4.0);
    {
        let s = g.settle();
        assert!(s.double_changed() && !s.triple_changed());
        assert_eq!(s.double(), 8.0);
    }
    // given and given back before a settle: nothing to do
    g.set_b(5.0);
    g.set_b(1.0);
    assert!(!g.is_stale());
}

/// `book_rust.rs`, `kept_fields_are_what_next_said_at_the_settle_before`.
#[test]
fn kept_fields_are_what_next_said_at_the_settle_before() {
    let mut g = Acc::new(AccInputs { step: 2, total: 1 });
    assert_eq!(g.total(), 1);
    {
        let s = g.settle();
        assert_eq!(s.total(), 3); // next.total
        assert!(!s.big());
    }
    assert_eq!(g.total(), 3);
    {
        let s = g.settle();
        assert_eq!(s.total(), 5);
    }
    g.set_step(10);
    let s = g.settle();
    assert_eq!(s.total(), 15);
    assert!(s.big());
}

#[test]
fn a_total_out_of_int64_goes_back_to_zero_and_grown_stays_exact() {
    let mut g = Acc::new(AccInputs { step: 1, total: i64::MAX });
    let s = g.settle();
    assert_eq!(s.grown(), i64::MAX as i128 + 1);
    assert_eq!(s.total(), 0);
    assert_eq!(g.total(), 0);
    // from 0: 1, 2, ...
    assert_eq!(g.settle().total(), 1);
    assert_eq!(g.settle().total(), 2);
}

#[test]
fn kept_state_is_const_capable() {
    const AFTER_THREE: i64 = {
        let mut g = Acc::new(AccInputs { step: 2, total: 0 });
        g.settle();
        g.settle();
        g.settle().total()
    };
    assert_eq!(AFTER_THREE, 6);
    const DOUBLE: f64 = {
        let mut g = Scale::new(ScaleInputs { a: 1.0, b: 1.0 });
        g.set_a(2.5);
        g.settle().double()
    };
    assert_eq!(DOUBLE, 5.0);
}

#[test]
fn an_update_gives_several_inputs_and_the_kept_value_anew() {
    let mut g = Scale::new(ScaleInputs { a: 1.0, b: 1.0 });
    g.settle();
    g.update(|i| {
        i.a = 0.1;
        i.b = 0.1;
    });
    assert_eq!(g.to_inputs(), ScaleInputs { a: 0.1, b: 0.1 });
    let s = g.settle();
    assert!(s.double_changed() && s.triple_changed());
    assert_eq!(s.triple(), 0.1 * 3.0);

    let mut a = Acc::new(AccInputs { step: 2, total: 1 });
    assert_eq!(a.settle().total(), 3);
    assert_eq!(a.to_inputs(), AccInputs { total: 3, step: 2 });
    // the kept value given anew, with a new step: the next settle starts from it
    a.update(|i| {
        i.total = 100;
        i.step = -1;
    });
    assert_eq!(a.total(), 100);
    assert_eq!(a.settle().total(), 99);
    // given as it is: nothing to do but carry on
    a.update(|i| i.total = 99);
    assert_eq!(a.settle().total(), 98);
}
