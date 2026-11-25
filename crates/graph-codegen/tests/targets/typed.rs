//! Target for sets as types, the same set as one type, and inputs changed together
//! (the designer, 2026-11-24: "parse, don't validate"; "shared types get aliases"):
//!
//! ```text
//! Count: Int32: >= 0: <= 999;
//! Age:   Count;
//! Small: Count: < 10;
//! Span:  { lo: Count, hi: Count, lo <= hi: true, width: hi - lo };
//! Ages:  { a: Age, b: Small, total: a + b };
//! export Span; export Ages;
//! ```
//!
//! - `Count` is narrower than `i32`, so it is a type of its own that only its `new` makes.
//!   `Age` is the same set by another name: `pub type Age = Count;`, the same type, so a
//!   `Count` is an `Age` with no conversion. `Small` is another set (narrower), so another
//!   type, with its own test (`0..=9`: what the compiler knows of `Count: < 10`).
//! - The two exports read the same set: the type is written once, outside both modules.
//! - `Span`'s inputs are `Count`s, so the only test left to it is the one no single value
//!   can know, `lo <= hi`. `update` gives several inputs at once and tests them together:
//!   `(2, 9)` to `(20, 30)` goes through in one step, where `set_lo(20)` alone is refused.
//!   Refused, nothing changes: not the inputs, not the outputs of the last settle.
//! - `update` works on a copy of the inputs (`to_inputs`; here a copy of two numbers), tests
//!   it, then gives each input that differs from what the struct has to what its setter
//!   does, so only what a changed input reaches is worked out again.

#![allow(unused_imports)]

use graph_runtime::Refusal;

/// `Count`: `Int32: >= 0: <= 999`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Count(i32);
impl Count {
    /// A value is refused when it is not in `Count`.
    pub const REFUSAL: Refusal = Refusal::new("Count", "", "`x >= 0 && x <= 999` does not hold", 1, 0);
    /// # Errors
    ///
    /// [`Self::REFUSAL`] when `v` is not in `Count`.
    pub const fn new(v: i32) -> Result<Self, Refusal> {
        match v {
            0..=999 => Ok(Self(v)),
            _ => Err(Self::REFUSAL),
        }
    }
    /// The value.
    pub const fn get(self) -> i32 {
        self.0
    }
}

/// `Age`: `Count`, the same set.
pub type Age = Count;

/// `Small`: `Count: < 10`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Small(i32);
impl Small {
    /// A value is refused when it is not in `Small`.
    pub const REFUSAL: Refusal = Refusal::new("Small", "", "`x >= 0 && x <= 9` does not hold", 3, 0);
    /// # Errors
    ///
    /// [`Self::REFUSAL`] when `v` is not in `Small`.
    pub const fn new(v: i32) -> Result<Self, Refusal> {
        match v {
            0..=9 => Ok(Self(v)),
            _ => Err(Self::REFUSAL),
        }
    }
    /// The value.
    pub const fn get(self) -> i32 {
        self.0
    }
}

pub use ages::{Ages, AgesInputs, AgesOutputs, AgesSettled};
pub use span::{Span, SpanInputs, SpanOutputs, SpanSettled};

// ================================================================ Span

mod span {
    use super::{Count, Refusal};
    use core::convert::Infallible;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct SpanInputs {
        pub lo: Count,
        pub hi: Count,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct SpanOutputs {
        pub width: i32,
    }

    #[derive(Clone, Debug)]
    pub struct Span {
        lo: Count,
        hi: Count,
        width: i32,
        stale: bool,
        width_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct SpanSettled<'a> {
        g: &'a Span,
    }

    impl Span {
        /// `lo <= hi: true` does not hold.
        pub const LO_ABOVE_HI: Refusal = Refusal::new("Span", "lo, hi", "`lo <= hi: true` does not hold", 4, 30);

        /// # Errors
        ///
        /// [`Self::LO_ABOVE_HI`] when `lo > hi`.
        pub const fn new(inputs: SpanInputs) -> Result<Self, Refusal> {
            let SpanInputs { lo, hi } = inputs;
            if lo.get() > hi.get() {
                return Err(Self::LO_ABOVE_HI);
            }
            Ok(Self { lo, hi, width: hi.get() - lo.get(), stale: false, width_changed: false })
        }

        /// The inputs the next `settle` works from.
        pub const fn to_inputs(&self) -> SpanInputs {
            SpanInputs { lo: self.lo, hi: self.hi }
        }

        /// Changes several inputs at once: `lo <= hi` is tested on the inputs as `f` leaves
        /// them, then each that changed is set as its setter sets it. Refused, nothing
        /// changes.
        ///
        /// # Errors
        ///
        /// [`Self::LO_ABOVE_HI`] when `lo > hi`.
        pub fn update(&mut self, f: impl FnOnce(&mut SpanInputs)) -> Result<(), Refusal> {
            let mut next = self.to_inputs();
            f(&mut next);
            if next.lo.get() > next.hi.get() {
                return Err(Self::LO_ABOVE_HI);
            }
            self.put_lo(next.lo);
            self.put_hi(next.hi);
            Ok(())
        }

        /// Sets `lo`, as `update(|i| i.lo = v)` does.
        ///
        /// # Errors
        ///
        /// [`Self::LO_ABOVE_HI`] when `v` is above `hi`; the struct keeps the old `lo`.
        pub const fn set_lo(&mut self, v: Count) -> Result<(), Refusal> {
            if v.get() > self.hi.get() {
                return Err(Self::LO_ABOVE_HI);
            }
            self.put_lo(v);
            Ok(())
        }

        /// Sets `hi`, as `update(|i| i.hi = v)` does.
        ///
        /// # Errors
        ///
        /// [`Self::LO_ABOVE_HI`] when `v` is below `lo`; the struct keeps the old `hi`.
        pub const fn set_hi(&mut self, v: Count) -> Result<(), Refusal> {
            if self.lo.get() > v.get() {
                return Err(Self::LO_ABOVE_HI);
            }
            self.put_hi(v);
            Ok(())
        }

        const fn put_lo(&mut self, v: Count) {
            if self.lo.get() != v.get() {
                self.lo = v;
                self.stale = true;
            }
        }

        const fn put_hi(&mut self, v: Count) {
            if self.hi.get() != v.get() {
                self.hi = v;
                self.stale = true;
            }
        }

        /// Would `settle` do any work?
        pub const fn is_stale(&self) -> bool {
            self.stale
        }

        /// Brings every output up to date with the inputs given since the last settle.
        pub const fn settle(&mut self) -> SpanSettled<'_> {
            self.width_changed = false;
            if self.stale {
                let v = self.hi.get() - self.lo.get();
                self.width_changed = v != self.width;
                self.width = v;
                self.stale = false;
            }
            SpanSettled { g: self }
        }

        /// The outputs of the last settle.
        pub const fn settled(&self) -> SpanSettled<'_> {
            SpanSettled { g: self }
        }
    }

    impl SpanSettled<'_> {
        /// `hi - lo`: both in `0..=999`, so an `i32` holds it.
        pub const fn width(self) -> i32 {
            self.g.width
        }
        /// Whether `width` changed in the last settle.
        pub const fn width_changed(self) -> bool {
            self.g.width_changed
        }
        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(self) -> SpanOutputs {
            SpanOutputs { width: self.g.width }
        }
    }

    graph_runtime::impl_graph!(Span, SpanInputs, SpanOutputs, SpanSettled, Refusal, result, Infallible, ok, view);
}

// ================================================================ Ages

mod ages {
    use super::{Age, Small};
    use core::convert::Infallible;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
    pub struct AgesInputs {
        pub a: Age,
        pub b: Small,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct AgesOutputs {
        pub total: i32,
    }

    #[derive(Clone, Debug)]
    pub struct Ages {
        a: Age,
        b: Small,
        total: i32,
        stale: bool,
        total_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct AgesSettled<'a> {
        g: &'a Ages,
    }

    impl Ages {
        /// Nothing to test: each input is of its set's type.
        #[must_use]
        pub const fn new(inputs: AgesInputs) -> Self {
            let AgesInputs { a, b } = inputs;
            Self { a, b, total: a.get() + b.get(), stale: false, total_changed: false }
        }

        /// The inputs the next `settle` works from.
        pub const fn to_inputs(&self) -> AgesInputs {
            AgesInputs { a: self.a, b: self.b }
        }

        /// Changes several inputs at once, each as its setter would.
        pub fn update(&mut self, f: impl FnOnce(&mut AgesInputs)) {
            let mut next = self.to_inputs();
            f(&mut next);
            self.set_a(next.a);
            self.set_b(next.b);
        }

        /// Sets `a`; the next `settle` reports what it reaches.
        pub const fn set_a(&mut self, v: Age) {
            if self.a.get() != v.get() {
                self.a = v;
                self.stale = true;
            }
        }

        /// Sets `b`; the next `settle` reports what it reaches.
        pub const fn set_b(&mut self, v: Small) {
            if self.b.get() != v.get() {
                self.b = v;
                self.stale = true;
            }
        }

        /// Would `settle` do any work?
        pub const fn is_stale(&self) -> bool {
            self.stale
        }

        /// Brings every output up to date with the inputs given since the last settle.
        pub const fn settle(&mut self) -> AgesSettled<'_> {
            self.total_changed = false;
            if self.stale {
                let v = self.a.get() + self.b.get();
                self.total_changed = v != self.total;
                self.total = v;
                self.stale = false;
            }
            AgesSettled { g: self }
        }

        /// The outputs of the last settle.
        pub const fn settled(&self) -> AgesSettled<'_> {
            AgesSettled { g: self }
        }
    }

    impl AgesSettled<'_> {
        pub const fn total(self) -> i32 {
            self.g.total
        }
        /// Whether `total` changed in the last settle.
        pub const fn total_changed(self) -> bool {
            self.g.total_changed
        }
        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(self) -> AgesOutputs {
            AgesOutputs { total: self.g.total }
        }
    }

    graph_runtime::impl_graph!(Ages, AgesInputs, AgesOutputs, AgesSettled, Infallible, ok, Infallible, ok, view);
}

// ---------------------------------------------------------------- the scenarios

fn c(v: i32) -> Count {
    Count::new(v).unwrap()
}

#[test]
fn two_inputs_valid_only_together_go_through_together() {
    let mut s = Span::new(SpanInputs { lo: c(2), hi: c(9) }).unwrap();
    assert_eq!(s.settle().width(), 7);
    // one at a time, the first is refused: 20 > 9
    assert_eq!(s.set_lo(c(20)), Err(Span::LO_ABOVE_HI));
    // together, they are tested together
    s.update(|i| {
        i.lo = c(20);
        i.hi = c(30);
    })
    .unwrap();
    assert_eq!(s.settle().width(), 10);
}

#[test]
fn a_refused_update_keeps_the_inputs_and_the_outputs() {
    let mut s = Span::new(SpanInputs { lo: c(2), hi: c(9) }).unwrap();
    s.settle();
    let e = s
        .update(|i| {
            i.lo = c(50);
            i.hi = c(40);
        })
        .unwrap_err();
    assert_eq!((e.set, e.inputs), ("Span", "lo, hi"));
    assert_eq!(s.to_inputs(), SpanInputs { lo: c(2), hi: c(9) });
    assert!(!s.is_stale());
    assert_eq!(s.settled().width(), 7);
}

#[test]
fn the_same_set_is_the_same_type_and_another_set_another() {
    // an `Age` is a `Count`: no conversion
    let a: Age = c(40);
    let mut g = Ages::new(AgesInputs { a, b: Small::new(3).unwrap() });
    assert_eq!(g.settle().total(), 43);
    // a value of `Count` is not one of `Small`
    assert!(Small::new(10).is_err());
    assert_eq!(Small::new(10).unwrap_err().set, "Small");
    g.update(|i| i.a = c(1));
    assert_eq!(g.settle().total(), 4);
}
