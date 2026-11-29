//! Target for sets as types, the same set as one type, and inputs changed together
//! (the designer, 2026-11-24: "parse, don't validate"; "shared types get aliases"):
//!
//! ```text
//! Count: Int32: >= 0: <= 999;
//! Age:   Count;
//! Small: Count: < 10;
//! Span:  { lo: Count, hi: Count, lo <= hi: true, width: hi - lo };
//! Ages:  { a: Age, b: Small, total: a + b };
//! Span.build.visible: true; Ages.build.visible: true;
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
//!   `update` gives `f` a copy of the inputs (two numbers) and makes the struct anew from
//!   what `f` leaves (`*self = Self::new(next)?`), so refused, nothing changes.
//! - Each output is one subtraction or addition, cheaper than the test of a cell: a struct
//!   is its inputs alone, and each getter works its output out when read (a `const fn`).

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

pub use ages::{Ages, AgesInputs, AgesOutputs};
pub use span::{Span, SpanInputs, SpanOutputs};

// ================================================================ Span

mod span {
    use super::{Count, Refusal};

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
        inputs: SpanInputs,
    }

    impl Span {
        /// `lo <= hi: true` does not hold.
        pub const LO_ABOVE_HI: Refusal = Refusal::new("Span", "lo, hi", "`lo <= hi: true` does not hold", 4, 30);

        /// # Errors
        ///
        /// [`Self::LO_ABOVE_HI`] when `lo > hi`.
        pub const fn new(inputs: SpanInputs) -> Result<Self, Refusal> {
            if inputs.lo.get() > inputs.hi.get() {
                return Err(Self::LO_ABOVE_HI);
            }
            Ok(Self { inputs })
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &SpanInputs {
            &self.inputs
        }

        /// Changes several inputs at once: `lo <= hi` is tested on the inputs as `f` leaves
        /// them, and refused, nothing changes.
        ///
        /// # Errors
        ///
        /// [`Self::LO_ABOVE_HI`] when `lo > hi`.
        pub fn update(&mut self, f: impl FnOnce(&mut SpanInputs)) -> Result<(), Refusal> {
            let mut next = self.inputs;
            f(&mut next);
            *self = Self::new(next)?;
            Ok(())
        }

        /// `update(|i| i.lo = v)`.
        ///
        /// # Errors
        ///
        /// [`Self::LO_ABOVE_HI`] when `v` is above `hi`; the struct keeps the old `lo`.
        pub fn set_lo(&mut self, v: Count) -> Result<(), Refusal> {
            self.update(|i| i.lo = v)
        }

        /// `update(|i| i.hi = v)`.
        ///
        /// # Errors
        ///
        /// [`Self::LO_ABOVE_HI`] when `v` is below `lo`; the struct keeps the old `hi`.
        pub fn set_hi(&mut self, v: Count) -> Result<(), Refusal> {
            self.update(|i| i.hi = v)
        }

        /// `hi - lo`: both in `0..=999`, so an `i32` holds it.
        pub const fn width(&self) -> i32 {
            self.inputs.hi.get() - self.inputs.lo.get()
        }

        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(&self) -> SpanOutputs {
            SpanOutputs { width: self.width() }
        }
    }

    graph_runtime::impl_graph!(Span, SpanInputs, SpanOutputs, Refusal, result);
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
        inputs: AgesInputs,
    }

    impl Ages {
        /// Nothing to test: each input is of its set's type.
        #[must_use]
        pub const fn new(inputs: AgesInputs) -> Self {
            Self { inputs }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &AgesInputs {
            &self.inputs
        }

        /// Changes several inputs at once (nothing is kept to forget, nothing can be
        /// refused).
        pub fn update(&mut self, f: impl FnOnce(&mut AgesInputs)) {
            f(&mut self.inputs);
        }

        /// `update(|i| i.a = v)`.
        pub fn set_a(&mut self, v: Age) {
            self.update(|i| i.a = v);
        }

        /// `update(|i| i.b = v)`.
        pub fn set_b(&mut self, v: Small) {
            self.update(|i| i.b = v);
        }

        /// `a + b`: both in `0..=999`, so an `i32` holds it.
        pub const fn total(&self) -> i32 {
            self.inputs.a.get() + self.inputs.b.get()
        }

        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(&self) -> AgesOutputs {
            AgesOutputs { total: self.total() }
        }
    }

    graph_runtime::impl_graph!(Ages, AgesInputs, AgesOutputs, Infallible, ok);
}

// ---------------------------------------------------------------- the scenarios

fn c(v: i32) -> Count {
    Count::new(v).unwrap()
}

#[test]
fn two_inputs_valid_only_together_go_through_together() {
    let mut s = Span::new(SpanInputs { lo: c(2), hi: c(9) }).unwrap();
    assert_eq!(s.width(), 7);
    // one at a time, the first is refused: 20 > 9
    assert_eq!(s.set_lo(c(20)), Err(Span::LO_ABOVE_HI));
    // together, they are tested together
    s.update(|i| {
        i.lo = c(20);
        i.hi = c(30);
    })
    .unwrap();
    assert_eq!(s.width(), 10);
}

#[test]
fn a_refused_update_keeps_the_inputs_and_the_outputs() {
    let mut s = Span::new(SpanInputs { lo: c(2), hi: c(9) }).unwrap();
    let e = s
        .update(|i| {
            i.lo = c(50);
            i.hi = c(40);
        })
        .unwrap_err();
    assert_eq!((e.set, e.inputs), ("Span", "lo, hi"));
    assert_eq!(*s.inputs(), SpanInputs { lo: c(2), hi: c(9) });
    assert_eq!(s.width(), 7);
}

#[test]
fn the_same_set_is_the_same_type_and_another_set_another() {
    // an `Age` is a `Count`: no conversion
    let a: Age = c(40);
    let mut g = Ages::new(AgesInputs { a, b: Small::new(3).unwrap() });
    assert_eq!(g.total(), 43);
    // a value of `Count` is not one of `Small`
    assert!(Small::new(10).is_err());
    assert_eq!(Small::new(10).unwrap_err().set, "Small");
    g.update(|i| i.a = c(1));
    assert_eq!(g.total(), 4);
}
