//! Targets for exact numbers that are not whole (book: "What the compiler makes",
//! `crates/graph/tests/rationals_rust.rs`):
//!
//! ```text
//! THIRD:  1 / 3;
//! split:  { cents: Int32 & >= 0, people: Int32 & >= 1 & <= 12, each: cents / people, over: each > 100 };
//! scaled: { amount: Rational & >= 0, by: Int32 & >= 1 & <= 8, out: amount * by / 3 };
//! ```
//!
//! A known number that is not whole is a `const` `Ratio` of the narrowest integers that hold
//! its numerator and denominator (`Ratio::new_raw` is a `const fn`). One worked out as the
//! program runs is a `Ratio` when the compiler can bound its integers: `cents / people` has a
//! numerator at most `cents` (an `i32` from 0 up) and a denominator at most 12, and `Ratio`'s
//! work on it (a greatest common divisor, a change of sign) stays within those, so it is a
//! `Ratio<i32>` made by `Ratio::new`, and `+`, `*` and `<` are `Ratio`'s own, which cannot
//! overflow here. An input whose set says nothing of its denominator (`Rational & >= 0`) is a
//! `BigRational`, tested at the door, and what is made from it is one too.
//!
//! `Ratio`'s arithmetic and comparisons are not `const`, so the structs' functions that work
//! with them are plain `fn`s.

#![allow(unused_imports)]

use graph_runtime::Mismatch;

pub use scaled::{Scaled, ScaledInputs, ScaledOutputs, ScaledSettled};
pub use split::{Split, SplitInputs, SplitOutputs, SplitSettled};

/// `1 / 3`, made when compiling.
pub const THIRD: graph_std::Ratio<i32> = graph_std::Ratio::new_raw(1, 3);

// ================================================================ split: cents / people

mod split {
    use super::Mismatch;
    use core::convert::Infallible;
    use graph_std::Ratio;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct SplitInputs {
        pub cents: i32,
        pub people: i32,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct SplitOutputs {
        pub each: Ratio<i32>,
        pub over: bool,
    }

    #[derive(Clone, Debug)]
    pub struct Split {
        cents: i32,
        people: i32,
        each: Ratio<i32>,
        over: bool,
        stale: bool,
        each_changed: bool,
        over_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct SplitSettled<'a> {
        g: &'a Split,
    }

    const fn people_in_range(people: i32) -> bool {
        matches!(people, 1..=12)
    }

    /// Exact: the numerator is at most `cents`, the denominator at most 12.
    fn each(cents: i32, people: i32) -> Ratio<i32> {
        Ratio::new(cents, people)
    }

    impl Split {
        /// `cents` is not in its set: `cents >= 0` does not hold.
        pub const CENTS_NOT_UINT32: Mismatch = Mismatch::at(2, 10);
        /// `people` is not in its set: `people >= 1 && people <= 12` does not hold.
        pub const PEOPLE_OUT_OF_RANGE: Mismatch = Mismatch::at(2, 31);

        /// # Errors
        ///
        /// [`Self::CENTS_NOT_UINT32`] when `cents >= 0` does not hold.
        /// [`Self::PEOPLE_OUT_OF_RANGE`] when `people >= 1 && people <= 12` does not hold.
        pub fn new(inputs: SplitInputs) -> Result<Self, Mismatch> {
            if inputs.cents < 0 {
                return Err(Self::CENTS_NOT_UINT32);
            }
            if !people_in_range(inputs.people) {
                return Err(Self::PEOPLE_OUT_OF_RANGE);
            }
            let SplitInputs { cents, people } = inputs;
            let each = each(cents, people);
            Ok(Self {
                cents,
                people,
                each,
                over: each > Ratio::from_integer(100),
                stale: false,
                each_changed: false,
                over_changed: false,
            })
        }

        /// Sets `cents`; the next `settle` reports what it reaches.
        ///
        /// # Errors
        ///
        /// [`Self::CENTS_NOT_UINT32`] when `cents >= 0` does not hold; the struct keeps the old `cents`.
        pub fn set_cents(&mut self, v: i32) -> Result<(), Mismatch> {
            if v < 0 {
                return Err(Self::CENTS_NOT_UINT32);
            }
            if self.cents != v {
                self.cents = v;
                self.stale = true;
            }
            Ok(())
        }

        /// Sets `people`; the next `settle` reports what it reaches.
        ///
        /// # Errors
        ///
        /// [`Self::PEOPLE_OUT_OF_RANGE`] when `people >= 1 && people <= 12` does not hold; the struct keeps the old `people`.
        pub fn set_people(&mut self, v: i32) -> Result<(), Mismatch> {
            if !people_in_range(v) {
                return Err(Self::PEOPLE_OUT_OF_RANGE);
            }
            if self.people != v {
                self.people = v;
                self.stale = true;
            }
            Ok(())
        }

        /// Would `settle` do any work?
        pub const fn is_stale(&self) -> bool {
            self.stale
        }

        /// Brings every output up to date with the inputs given since the last settle.
        pub fn settle(&mut self) -> SplitSettled<'_> {
            self.each_changed = false;
            self.over_changed = false;
            if self.stale {
                let each = each(self.cents, self.people);
                let over = each > Ratio::from_integer(100);
                self.each_changed = self.each != each;
                self.each = each;
                self.over_changed = self.over != over;
                self.over = over;
                self.stale = false;
            }
            SplitSettled { g: self }
        }

        /// The outputs of the last settle.
        pub const fn settled(&self) -> SplitSettled<'_> {
            SplitSettled { g: self }
        }
    }

    impl SplitSettled<'_> {
        pub const fn each(self) -> Ratio<i32> {
            self.g.each
        }
        /// Whether `each` changed in the last settle.
        pub const fn each_changed(self) -> bool {
            self.g.each_changed
        }
        pub const fn over(self) -> bool {
            self.g.over
        }
        /// Whether `over` changed in the last settle.
        pub const fn over_changed(self) -> bool {
            self.g.over_changed
        }
        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(self) -> SplitOutputs {
            SplitOutputs { each: self.g.each, over: self.g.over }
        }
    }

    graph_runtime::impl_graph!(Split, SplitInputs, SplitOutputs, SplitSettled, Mismatch, result, Infallible, ok, view);
}

// ================================================================ scaled: amount * by / 3

mod scaled {
    use super::Mismatch;
    use core::convert::Infallible;
    use graph_std::{BigInt, BigRational};

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct ScaledInputs {
        pub amount: BigRational,
        pub by: i32,
    }

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct ScaledOutputs {
        pub out: BigRational,
    }

    #[derive(Clone, Debug)]
    pub struct Scaled {
        amount: BigRational,
        by: i32,
        out: BigRational,
        stale: bool,
        out_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct ScaledSettled<'a> {
        g: &'a Scaled,
    }

    /// `amount >= 0`, read where it is.
    fn amount_in_set(amount: &BigRational) -> bool {
        *amount >= BigRational::from_integer(BigInt::from(0))
    }

    const fn by_in_range(by: i32) -> bool {
        matches!(by, 1..=8)
    }

    fn out(amount: &BigRational, by: i32) -> BigRational {
        amount * BigInt::from(by) / BigInt::from(3)
    }

    impl Scaled {
        /// `amount` is not in its set.
        pub const AMOUNT_NOT_IN_SET: Mismatch = Mismatch::at(3, 10);
        /// `by` is not in its set: `by >= 1 && by <= 8` does not hold.
        pub const BY_OUT_OF_RANGE: Mismatch = Mismatch::at(3, 35);

        /// # Errors
        ///
        /// [`Self::AMOUNT_NOT_IN_SET`] when `amount` is not in its set.
        /// [`Self::BY_OUT_OF_RANGE`] when `by >= 1 && by <= 8` does not hold.
        pub fn new(inputs: ScaledInputs) -> Result<Self, Mismatch> {
            if !amount_in_set(&inputs.amount) {
                return Err(Self::AMOUNT_NOT_IN_SET);
            }
            if !by_in_range(inputs.by) {
                return Err(Self::BY_OUT_OF_RANGE);
            }
            let ScaledInputs { amount, by } = inputs;
            let out = out(&amount, by);
            Ok(Self { amount, by, out, stale: false, out_changed: false })
        }

        /// Sets `amount`; the next `settle` reports what it reaches.
        ///
        /// # Errors
        ///
        /// [`Self::AMOUNT_NOT_IN_SET`] when `amount` is not in its set; the struct keeps the old `amount`.
        pub fn set_amount(&mut self, v: impl Into<BigRational>) -> Result<(), Mismatch> {
            let v = v.into();
            if !amount_in_set(&v) {
                return Err(Self::AMOUNT_NOT_IN_SET);
            }
            if self.amount != v {
                self.amount = v;
                self.stale = true;
            }
            Ok(())
        }

        /// Sets `by`; the next `settle` reports what it reaches.
        ///
        /// # Errors
        ///
        /// [`Self::BY_OUT_OF_RANGE`] when `by >= 1 && by <= 8` does not hold; the struct keeps the old `by`.
        pub fn set_by(&mut self, v: i32) -> Result<(), Mismatch> {
            if !by_in_range(v) {
                return Err(Self::BY_OUT_OF_RANGE);
            }
            if self.by != v {
                self.by = v;
                self.stale = true;
            }
            Ok(())
        }

        /// Would `settle` do any work?
        pub const fn is_stale(&self) -> bool {
            self.stale
        }

        /// Brings every output up to date with the inputs given since the last settle.
        pub fn settle(&mut self) -> ScaledSettled<'_> {
            self.out_changed = false;
            if self.stale {
                let out = out(&self.amount, self.by);
                self.out_changed = self.out != out;
                self.out = out;
                self.stale = false;
            }
            ScaledSettled { g: self }
        }

        /// The outputs of the last settle.
        pub const fn settled(&self) -> ScaledSettled<'_> {
            ScaledSettled { g: self }
        }
    }

    impl<'a> ScaledSettled<'a> {
        pub const fn out(self) -> &'a BigRational {
            &self.g.out
        }
        /// Whether `out` changed in the last settle.
        pub const fn out_changed(self) -> bool {
            self.g.out_changed
        }
        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(self) -> ScaledOutputs {
            ScaledOutputs { out: self.g.out.clone() }
        }
    }

    graph_runtime::impl_graph!(Scaled, ScaledInputs, ScaledOutputs, ScaledSettled, Mismatch, result, Infallible, ok, view);
}

// ---------------------------------------------------------------- the scenarios

use graph_std::{BigInt, BigRational, Ratio};

#[test]
fn third_is_a_const_ratio() {
    const T: Ratio<i32> = THIRD;
    assert_eq!(T * 3, Ratio::from_integer(1));
}

#[test]
fn split_shares_exactly() {
    let mut g = Split::new(SplitInputs { cents: 1000, people: 3 }).unwrap();
    let s = g.settle();
    assert_eq!(s.each(), Ratio::new(1000, 3));
    assert!(s.over());
    // the shares add up to the whole, exactly
    assert_eq!(s.each() * 3, Ratio::from_integer(1000));
    g.set_people(12).unwrap();
    let s = g.settle();
    assert_eq!(s.each(), Ratio::new(250, 3));
    assert!(s.each_changed() && s.over_changed() && !s.over());
    assert!(g.set_people(13).is_err());
    assert!(g.set_cents(-1).is_err());
    let mut g = Split::new(SplitInputs { cents: i32::MAX, people: 12 }).unwrap();
    assert_eq!(g.settle().each(), Ratio::new(i32::MAX, 12));
    assert!(Split::new(SplitInputs { cents: 1, people: 0 }).is_err());
}

#[test]
fn scaled_is_a_big_rational_tested_at_the_door() {
    let big = |n: i64, d: i64| BigRational::new(BigInt::from(n), BigInt::from(d));
    let mut g = Scaled::new(ScaledInputs { amount: big(3, 2), by: 4 }).unwrap();
    assert_eq!(g.settle().out(), &big(2, 1));
    assert!(g.set_amount(big(-1, 2)).is_err());
    g.set_amount(big(i64::MAX, 7)).unwrap();
    g.set_by(8).unwrap();
    assert_eq!(g.settle().out(), &(big(i64::MAX, 7) * BigInt::from(8) / BigInt::from(3)));
    assert!(Scaled::new(ScaledInputs { amount: big(-1, 3), by: 1 }).is_err());
}
