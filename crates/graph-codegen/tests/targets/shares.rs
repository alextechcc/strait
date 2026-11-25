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
//! overflow here. An input whose set says nothing of its denominator (`Rational: >= 0`) is a
//! `BigRational`, and what is made from it is one too.
//!
//! Each input's set is narrower than its Rust type, so each is a type of its own that only
//! its `new` makes (`Cents`, `People`, `Amount`, `By`): the tests that were the structs'
//! doors. Then neither struct has a condition left: `new` returns the struct, no setter can
//! fail, and `update` gives several inputs at once.
//!
//! `Ratio`'s arithmetic and comparisons are not `const`, so the structs' functions that work
//! with them are plain `fn`s.

#![allow(unused_imports)]

use graph_runtime::Refusal;

/// `cents`'s set, `Int32: >= 0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Cents(i32);
impl Cents {
    /// A value is refused when it is not in `Int32: >= 0`.
    pub const REFUSAL: Refusal = Refusal::new("Int32: >= 0", "", "`>= 0` does not hold", 2, 10);
    /// # Errors
    ///
    /// [`Self::REFUSAL`] when `v < 0`.
    pub const fn new(v: i32) -> Result<Self, Refusal> {
        if v < 0 {
            return Err(Self::REFUSAL);
        }
        Ok(Self(v))
    }
    /// The value.
    pub const fn get(self) -> i32 {
        self.0
    }
}

/// `people`'s set, `Int32: >= 1: <= 12`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct People(i32);
impl People {
    /// A value is refused when it is not in `Int32: >= 1: <= 12`.
    pub const REFUSAL: Refusal = Refusal::new("Int32: >= 1: <= 12", "", "`>= 1 && <= 12` does not hold", 2, 31);
    /// # Errors
    ///
    /// [`Self::REFUSAL`] when `v` is not in `1..=12`.
    pub const fn new(v: i32) -> Result<Self, Refusal> {
        match v {
            1..=12 => Ok(Self(v)),
            _ => Err(Self::REFUSAL),
        }
    }
    /// The value.
    pub const fn get(self) -> i32 {
        self.0
    }
}

/// `amount`'s set, `Rational: >= 0`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Amount(graph_std::BigRational);
impl Amount {
    /// A value is refused when it is not in `Rational: >= 0`.
    pub const REFUSAL: Refusal = Refusal::new("Rational: >= 0", "", "`>= 0` does not hold", 3, 10);
    /// # Errors
    ///
    /// [`Self::REFUSAL`] when `v < 0`.
    pub fn new(v: graph_std::BigRational) -> Result<Self, Refusal> {
        if v < graph_std::BigRational::from_integer(graph_std::BigInt::from(0)) {
            return Err(Self::REFUSAL);
        }
        Ok(Self(v))
    }
    /// The value.
    pub const fn get(&self) -> &graph_std::BigRational {
        &self.0
    }
    /// The value, given back.
    pub fn into_inner(self) -> graph_std::BigRational {
        self.0
    }
}

/// `by`'s set, `Int32: >= 1: <= 8`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct By(i32);
impl By {
    /// A value is refused when it is not in `Int32: >= 1: <= 8`.
    pub const REFUSAL: Refusal = Refusal::new("Int32: >= 1: <= 8", "", "`>= 1 && <= 8` does not hold", 3, 35);
    /// # Errors
    ///
    /// [`Self::REFUSAL`] when `v` is not in `1..=8`.
    pub const fn new(v: i32) -> Result<Self, Refusal> {
        match v {
            1..=8 => Ok(Self(v)),
            _ => Err(Self::REFUSAL),
        }
    }
    /// The value.
    pub const fn get(self) -> i32 {
        self.0
    }
}

pub use scaled::{Scaled, ScaledInputs, ScaledOutputs, ScaledSettled};
pub use split::{Split, SplitInputs, SplitOutputs, SplitSettled};

/// `1 / 3`, made when compiling.
pub const THIRD: graph_std::Ratio<i32> = graph_std::Ratio::new_raw(1, 3);

// ================================================================ split: cents / people

mod split {
    use super::{Cents, People};
    use core::convert::Infallible;
    use graph_std::Ratio;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct SplitInputs {
        pub cents: Cents,
        pub people: People,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct SplitOutputs {
        pub each: Ratio<i32>,
        pub over: bool,
    }

    #[derive(Clone, Debug)]
    pub struct Split {
        cents: Cents,
        people: People,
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

    /// Exact: the numerator is at most `cents`, the denominator at most 12.
    fn each(cents: Cents, people: People) -> Ratio<i32> {
        Ratio::new(cents.get(), people.get())
    }

    impl Split {
        /// Nothing to test: each input is of its set's type.
        #[must_use]
        pub fn new(inputs: SplitInputs) -> Self {
            let SplitInputs { cents, people } = inputs;
            let each = each(cents, people);
            Self {
                cents,
                people,
                each,
                over: each > Ratio::from_integer(100),
                stale: false,
                each_changed: false,
                over_changed: false,
            }
        }

        /// The inputs the next `settle` works from.
        pub const fn to_inputs(&self) -> SplitInputs {
            SplitInputs { cents: self.cents, people: self.people }
        }

        /// Changes several inputs at once, each as its setter would.
        pub fn update(&mut self, f: impl FnOnce(&mut SplitInputs)) {
            let mut next = self.to_inputs();
            f(&mut next);
            self.set_cents(next.cents);
            self.set_people(next.people);
        }

        /// Sets `cents`; the next `settle` reports what it reaches.
        pub const fn set_cents(&mut self, v: Cents) {
            if self.cents.get() != v.get() {
                self.cents = v;
                self.stale = true;
            }
        }

        /// Sets `people`; the next `settle` reports what it reaches.
        pub const fn set_people(&mut self, v: People) {
            if self.people.get() != v.get() {
                self.people = v;
                self.stale = true;
            }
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

    graph_runtime::impl_graph!(Split, SplitInputs, SplitOutputs, SplitSettled, Infallible, ok, Infallible, ok, view);
}

// ================================================================ scaled: amount * by / 3

mod scaled {
    use super::{Amount, By};
    use core::convert::Infallible;
    use graph_std::{BigInt, BigRational};

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct ScaledInputs {
        pub amount: Amount,
        pub by: By,
    }

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct ScaledOutputs {
        pub out: BigRational,
    }

    #[derive(Clone, Debug)]
    pub struct Scaled {
        amount: Amount,
        by: By,
        out: BigRational,
        stale: bool,
        out_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct ScaledSettled<'a> {
        g: &'a Scaled,
    }

    fn out(amount: &Amount, by: By) -> BigRational {
        amount.get() * BigInt::from(by.get()) / BigInt::from(3)
    }

    impl Scaled {
        /// Nothing to test: each input is of its set's type.
        #[must_use]
        pub fn new(inputs: ScaledInputs) -> Self {
            let ScaledInputs { amount, by } = inputs;
            let out = out(&amount, by);
            Self { amount, by, out, stale: false, out_changed: false }
        }

        /// The inputs the next `settle` works from.
        pub fn to_inputs(&self) -> ScaledInputs {
            ScaledInputs { amount: self.amount.clone(), by: self.by }
        }

        /// Changes several inputs at once, each as its setter would.
        pub fn update(&mut self, f: impl FnOnce(&mut ScaledInputs)) {
            let mut next = self.to_inputs();
            f(&mut next);
            self.set_amount(next.amount);
            self.set_by(next.by);
        }

        /// Sets `amount`; the next `settle` reports what it reaches.
        pub fn set_amount(&mut self, v: Amount) {
            if self.amount != v {
                self.amount = v;
                self.stale = true;
            }
        }

        /// Sets `by`; the next `settle` reports what it reaches.
        pub const fn set_by(&mut self, v: By) {
            if self.by.get() != v.get() {
                self.by = v;
                self.stale = true;
            }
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

    graph_runtime::impl_graph!(Scaled, ScaledInputs, ScaledOutputs, ScaledSettled, Infallible, ok, Infallible, ok, view);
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
    let c = |v| Cents::new(v).unwrap();
    let p = |v| People::new(v).unwrap();
    let mut g = Split::new(SplitInputs { cents: c(1000), people: p(3) });
    let s = g.settle();
    assert_eq!(s.each(), Ratio::new(1000, 3));
    assert!(s.over());
    // the shares add up to the whole, exactly
    assert_eq!(s.each() * 3, Ratio::from_integer(1000));
    g.set_people(p(12));
    let s = g.settle();
    assert_eq!(s.each(), Ratio::new(250, 3));
    assert!(s.each_changed() && s.over_changed() && !s.over());
    assert_eq!(People::new(13), Err(People::REFUSAL));
    assert_eq!(Cents::new(-1), Err(Cents::REFUSAL));
    let mut g = Split::new(SplitInputs { cents: c(i32::MAX), people: p(12) });
    assert_eq!(g.settle().each(), Ratio::new(i32::MAX, 12));
    assert!(People::new(0).is_err());
    // two inputs at once
    g.update(|i| {
        i.cents = c(60);
        i.people = p(4);
    });
    assert_eq!(g.to_inputs(), SplitInputs { cents: c(60), people: p(4) });
    assert_eq!(g.settle().each(), Ratio::from_integer(15));
}

#[test]
fn scaled_is_a_big_rational_of_its_sets_type() {
    let big = |n: i64, d: i64| BigRational::new(BigInt::from(n), BigInt::from(d));
    let a = |n, d| Amount::new(big(n, d)).unwrap();
    let by = |v| By::new(v).unwrap();
    let mut g = Scaled::new(ScaledInputs { amount: a(3, 2), by: by(4) });
    assert_eq!(g.settle().out(), &big(2, 1));
    assert_eq!(Amount::new(big(-1, 2)), Err(Amount::REFUSAL));
    assert!(Amount::new(big(0, 1)).is_ok());
    g.set_amount(a(i64::MAX, 7));
    g.set_by(by(8));
    assert_eq!(g.settle().out(), &(big(i64::MAX, 7) * BigInt::from(8) / BigInt::from(3)));
    assert!(By::new(9).is_err());
    g.update(|i| {
        i.amount = a(3, 1);
        i.by = by(1);
    });
    assert_eq!(g.to_inputs().amount.get(), &big(3, 1));
    assert_eq!(g.settle().out(), &big(1, 1));
}
