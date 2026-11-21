//! Targets for book section 12's `scale`, and for kept state: `acc` (the `counter`-like
//! struct of `crates/graph/tests/book_rust.rs`; the book's own `counter` is on hold,
//! OPEN_QUESTIONS #11).
//!
//! ```text
//! scale: { a: Float64, b: Float64, double: a * 2.0, triple: b * 3.0 };
//! acc:   { step: Int32, total: Int64, grown: total + step,
//!          next: { total: Int64 & match grown { t & Int64 => t, _ => 0 } },
//!          big: next.total > 5 };
//! ```
//!
//! Both are a few machine operations, so `settle` works out every output when anything
//! changed and compares each with its old value for `…_changed`: a dirty bit per output
//! would cost as much as the operation it saves. All `const`.

use crate::graph_runtime; // see targets.rs
use graph_runtime::Graph;

// ================================================================ scale

pub struct ScaleInputs {
    pub a: f64,
    pub b: f64,
}

#[derive(Clone, Debug)]
pub struct ScaleOutputs {
    pub double: f64,
    pub triple: f64,
}

pub struct Scale {
    a: f64,
    b: f64,
    double: f64,
    triple: f64,
    stale: bool,
    double_changed: bool,
    triple_changed: bool,
}

pub struct ScaleSettled<'a> {
    g: &'a Scale,
}

impl Scale {
    pub const fn new(inputs: ScaleInputs) -> Scale {
        let ScaleInputs { a, b } = inputs;
        Scale {
            a,
            b,
            double: a * 2.0,
            triple: b * 3.0,
            stale: false,
            double_changed: false,
            triple_changed: false,
        }
    }

    pub const fn set_a(&mut self, v: f64) {
        if self.a.to_bits() != v.to_bits() {
            self.a = v;
            self.stale = true;
        }
    }

    pub const fn set_b(&mut self, v: f64) {
        if self.b.to_bits() != v.to_bits() {
            self.b = v;
            self.stale = true;
        }
    }

    pub const fn is_stale(&self) -> bool {
        self.stale
    }

    pub const fn settle(&mut self) -> ScaleSettled<'_> {
        self.double_changed = false;
        self.triple_changed = false;
        if self.stale {
            let (double, triple) = (self.a * 2.0, self.b * 3.0);
            self.double_changed = double.to_bits() != self.double.to_bits();
            self.triple_changed = triple.to_bits() != self.triple.to_bits();
            (self.double, self.triple) = (double, triple);
            self.stale = false;
        }
        ScaleSettled { g: self }
    }

    pub const fn settled(&self) -> Option<ScaleSettled<'_>> {
        Some(ScaleSettled { g: self })
    }
}

impl ScaleSettled<'_> {
    pub const fn double(&self) -> &f64 {
        &self.g.double
    }
    pub const fn double_changed(&self) -> bool {
        self.g.double_changed
    }
    pub const fn triple(&self) -> &f64 {
        &self.g.triple
    }
    pub const fn triple_changed(&self) -> bool {
        self.g.triple_changed
    }
    pub const fn to_outputs(&self) -> ScaleOutputs {
        ScaleOutputs { double: self.g.double, triple: self.g.triple }
    }
}

impl Graph for Scale {
    type Inputs = ScaleInputs;
    type Outputs = ScaleOutputs;
    type Settled<'a> = ScaleSettled<'a>;
    type InputError = core::convert::Infallible;
    type Trap = core::convert::Infallible;
    fn try_new(inputs: ScaleInputs) -> Result<Self, Self::InputError> {
        Ok(Scale::new(inputs))
    }
    fn try_settle(&mut self) -> Result<ScaleSettled<'_>, Self::Trap> {
        Ok(self.settle())
    }
    fn last_settled(&self) -> Option<ScaleSettled<'_>> {
        self.settled()
    }
    fn needs_settle(&self) -> bool {
        self.is_stale()
    }
    fn outputs(&mut self) -> Result<ScaleOutputs, Self::Trap> {
        Ok(self.settle().to_outputs())
    }
}

// ================================================================ acc: kept state

pub struct AccInputs {
    pub total: i64,
    pub step: i32,
}

#[derive(Clone, Debug)]
pub struct AccOutputs {
    pub total: i64,
    pub big: bool,
    pub grown: i128,
}

pub struct Acc {
    step: i32,
    /// The kept field: what this settle starts from.
    total: i64,
    /// Whether the next settle takes `next.total` as its `total`: false until the first
    /// settle, which reports what `new` worked out from the `total` Rust gave.
    carry: bool,
    // the outputs
    grown: i128,
    next_total: i64,
    big: bool,
    stale: bool,
    grown_changed: bool,
    total_changed: bool,
    big_changed: bool,
}

pub struct AccSettled<'a> {
    g: &'a Acc,
}

/// `grown`, an `Int`: an `i64` plus an `i32` always fits an `i128`, so it is exact.
const fn grown(total: i64, step: i32) -> i128 {
    total as i128 + step as i128
}

/// `next.total`: `grown` when it is an `Int64`, else 0.
const fn next_total(total: i64, step: i32) -> i64 {
    match total.checked_add(step as i64) {
        Some(t) => t,
        None => 0,
    }
}

impl Acc {
    pub const fn new(inputs: AccInputs) -> Acc {
        let AccInputs { total, step } = inputs;
        let next = next_total(total, step);
        Acc {
            step,
            total,
            carry: false,
            grown: grown(total, step),
            next_total: next,
            big: next > 5,
            stale: false,
            grown_changed: false,
            total_changed: false,
            big_changed: false,
        }
    }

    /// The kept field's value at the next settle.
    pub const fn total(&self) -> &i64 {
        if self.carry {
            &self.next_total
        } else {
            &self.total
        }
    }

    pub const fn set_step(&mut self, v: i32) {
        if self.step != v {
            self.step = v;
            self.stale = true;
        }
    }

    pub const fn is_stale(&self) -> bool {
        self.stale || (self.carry && self.next_total != self.total)
    }

    pub const fn settle(&mut self) -> AccSettled<'_> {
        self.grown_changed = false;
        self.total_changed = false;
        self.big_changed = false;
        if self.carry && self.next_total != self.total {
            self.total = self.next_total;
            self.stale = true;
        }
        if self.stale {
            let (total, step) = (self.total, self.step);
            let g = grown(total, step);
            let next = next_total(total, step);
            let big = next > 5;
            self.grown_changed = g != self.grown;
            self.total_changed = next != self.next_total;
            self.big_changed = big != self.big;
            (self.grown, self.next_total, self.big) = (g, next, big);
            self.stale = false;
        }
        self.carry = true;
        AccSettled { g: self }
    }

    pub const fn settled(&self) -> Option<AccSettled<'_>> {
        Some(AccSettled { g: self })
    }
}

impl AccSettled<'_> {
    /// `next.total`
    pub const fn total(&self) -> &i64 {
        &self.g.next_total
    }
    pub const fn total_changed(&self) -> bool {
        self.g.total_changed
    }
    pub const fn big(&self) -> &bool {
        &self.g.big
    }
    pub const fn big_changed(&self) -> bool {
        self.g.big_changed
    }
    pub const fn grown(&self) -> &i128 {
        &self.g.grown
    }
    pub const fn grown_changed(&self) -> bool {
        self.g.grown_changed
    }
    pub const fn to_outputs(&self) -> AccOutputs {
        AccOutputs { total: self.g.next_total, big: self.g.big, grown: self.g.grown }
    }
}

impl Graph for Acc {
    type Inputs = AccInputs;
    type Outputs = AccOutputs;
    type Settled<'a> = AccSettled<'a>;
    type InputError = core::convert::Infallible;
    type Trap = core::convert::Infallible;
    fn try_new(inputs: AccInputs) -> Result<Self, Self::InputError> {
        Ok(Acc::new(inputs))
    }
    fn try_settle(&mut self) -> Result<AccSettled<'_>, Self::Trap> {
        Ok(self.settle())
    }
    fn last_settled(&self) -> Option<AccSettled<'_>> {
        self.settled()
    }
    fn needs_settle(&self) -> bool {
        self.is_stale()
    }
    fn outputs(&mut self) -> Result<AccOutputs, Self::Trap> {
        Ok(self.settle().to_outputs())
    }
}

// ---------------------------------------------------------------- the scenarios

/// `book_rust.rs`, `scale_runs_and_recomputes_only_what_changed` (the book's example).
#[test]
fn scale_runs_and_reports_only_what_changed() {
    let mut g = Scale::new(ScaleInputs { a: 1.0, b: 1.0 });
    {
        let s = g.settle();
        assert_eq!(*s.double(), 2.0);
        assert_eq!(*s.triple(), 3.0);
    }
    g.set_a(4.0);
    let s = g.settle();
    assert!(s.double_changed() && !s.triple_changed());
    assert_eq!(*s.double(), 8.0);
}

/// `book_rust.rs`, `kept_fields_are_what_next_said_at_the_settle_before`.
#[test]
fn kept_fields_are_what_next_said_at_the_settle_before() {
    let mut g = Acc::new(AccInputs { step: 2, total: 1 });
    assert_eq!(*g.total(), 1);
    {
        let s = g.settle();
        assert_eq!(*s.total(), 3); // next.total
        assert!(!*s.big());
    }
    assert_eq!(*g.total(), 3);
    {
        let s = g.settle();
        assert_eq!(*s.total(), 5);
    }
    g.set_step(10);
    let s = g.settle();
    assert_eq!(*s.total(), 15);
    assert!(*s.big());
}

#[test]
fn a_total_out_of_int64_goes_back_to_zero_and_grown_stays_exact() {
    let mut g = Acc::new(AccInputs { step: 1, total: i64::MAX });
    let s = g.settle();
    assert_eq!(*s.grown(), i64::MAX as i128 + 1);
    assert_eq!(*s.total(), 0);
    assert_eq!(*g.total(), 0);
    // from 0: 1, 2, ...
    assert_eq!(*g.settle().total(), 1);
    assert_eq!(*g.settle().total(), 2);
}

#[test]
fn kept_state_is_const_capable() {
    const AFTER_THREE: i64 = {
        let mut g = Acc::new(AccInputs { step: 2, total: 0 });
        g.settle();
        g.settle();
        *g.settle().total()
    };
    assert_eq!(AFTER_THREE, 6);
    const DOUBLE: f64 = {
        let mut g = Scale::new(ScaleInputs { a: 1.0, b: 1.0 });
        g.set_a(2.5);
        *g.settle().double()
    };
    assert_eq!(DOUBLE, 5.0);
}
