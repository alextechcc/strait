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
//! doors. Then neither struct has a condition left: `new` returns the struct and no update
//! can fail.
//!
//! Each struct keeps its inputs once, as given, and a cell per step worth keeping: `split`'s
//! `each` (a greatest common divisor, which `over` reads too) and `scaled`'s `out` (a
//! `BigRational`, lent by reference). `over` is one comparison of `each`, worked out where it
//! is read. The cells are `OnceCell`s, so the structs are `Send` but not `Sync`; a `Sync` one
//! would have a `std::sync::OnceLock` per step.
//!
//! `Ratio`'s arithmetic and comparisons are not `const`, so the getters that work with them
//! are plain `fn`s.

/// Exact numbers are graph-std's `bigrational` feature: named, so that a crate
/// without it is told which to switch on.
const _: graph_std::BigRationalFeature = graph_std::BigRationalFeature;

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

pub use scaled::{Scaled, ScaledInputs, ScaledOutputs};
pub use split::{Split, SplitInputs, SplitOutputs};

/// `1 / 3`, made when compiling.
pub const THIRD: graph_std::Ratio<i32> = graph_std::Ratio::new_raw(1, 3);

// ================================================================ split: cents / people

mod split {
    use super::{Cents, People};
    use core::cell::OnceCell;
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
        inputs: SplitInputs,
        each: OnceCell<Ratio<i32>>,
    }

    impl Split {
        /// Nothing to test: each input is of its set's type. Works nothing out.
        #[must_use]
        pub const fn new(inputs: SplitInputs) -> Self {
            Self { inputs, each: OnceCell::new() }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &SplitInputs {
            &self.inputs
        }

        /// Changes the inputs at once; a change of either forgets `each`.
        pub fn update(&mut self, f: impl FnOnce(&mut SplitInputs)) {
            let old = self.inputs;
            f(&mut self.inputs);
            if old != self.inputs {
                self.each.take();
            }
        }

        /// `update(|i| i.cents = v)`.
        pub fn set_cents(&mut self, v: Cents) {
            self.update(|i| i.cents = v);
        }

        /// `update(|i| i.people = v)`.
        pub fn set_people(&mut self, v: People) {
            self.update(|i| i.people = v);
        }

        /// `cents / people`, exact: the numerator is at most `cents`, the denominator at
        /// most 12.
        pub fn each(&self) -> Ratio<i32> {
            *self.each.get_or_init(|| Ratio::new(self.inputs.cents.get(), self.inputs.people.get()))
        }

        /// `each > 100`: one comparison, not worth a cell.
        pub fn over(&self) -> bool {
            self.each() > Ratio::from_integer(100)
        }

        /// The outputs by value (each worked out if it is not yet).
        #[must_use]
        pub fn to_outputs(&self) -> SplitOutputs {
            SplitOutputs { each: self.each(), over: self.over() }
        }
    }

    graph_runtime::impl_graph!(Split, SplitInputs, SplitOutputs, Infallible, ok, cells [each]);
}

// ================================================================ scaled: amount * by / 3

mod scaled {
    use super::{Amount, By};
    use core::cell::OnceCell;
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
        inputs: ScaledInputs,
        out: OnceCell<BigRational>,
    }

    impl Scaled {
        /// Nothing to test: each input is of its set's type. Works nothing out.
        #[must_use]
        pub const fn new(inputs: ScaledInputs) -> Self {
            Self { inputs, out: OnceCell::new() }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &ScaledInputs {
            &self.inputs
        }

        /// Changes the inputs at once; a change of either forgets `out`.
        pub fn update(&mut self, f: impl FnOnce(&mut ScaledInputs)) {
            let old = self.inputs.clone();
            f(&mut self.inputs);
            if old != self.inputs {
                self.out.take();
            }
        }

        /// `update(|i| i.amount = v)`.
        pub fn set_amount(&mut self, v: Amount) {
            self.update(|i| i.amount = v);
        }

        /// `update(|i| i.by = v)`.
        pub fn set_by(&mut self, v: By) {
            self.update(|i| i.by = v);
        }

        pub fn out(&self) -> &BigRational {
            self.out.get_or_init(|| self.inputs.amount.get() * BigInt::from(self.inputs.by.get()) / BigInt::from(3))
        }

        /// The outputs by value (each worked out if it is not yet).
        #[must_use]
        pub fn to_outputs(&self) -> ScaledOutputs {
            ScaledOutputs { out: self.out().clone() }
        }
    }

    graph_runtime::impl_graph!(Scaled, ScaledInputs, ScaledOutputs, Infallible, ok, cells [out]);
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
    assert_eq!(g.each(), Ratio::new(1000, 3));
    assert!(g.over());
    // the shares add up to the whole, exactly
    assert_eq!(g.each() * 3, Ratio::from_integer(1000));
    let (each, over) = (g.each(), g.over());
    g.set_people(p(12));
    assert_eq!(g.each(), Ratio::new(250, 3));
    assert!(g.each() != each && g.over() != over && !g.over());
    assert_eq!(People::new(13), Err(People::REFUSAL));
    assert_eq!(Cents::new(-1), Err(Cents::REFUSAL));
    let mut g = Split::new(SplitInputs { cents: c(i32::MAX), people: p(12) });
    assert_eq!(g.each(), Ratio::new(i32::MAX, 12));
    assert!(People::new(0).is_err());
    // two inputs at once
    g.update(|i| {
        i.cents = c(60);
        i.people = p(4);
    });
    assert_eq!(g.inputs(), &SplitInputs { cents: c(60), people: p(4) });
    assert_eq!(g.each(), Ratio::from_integer(15));
}

#[test]
fn scaled_is_a_big_rational_of_its_sets_type() {
    let big = |n: i64, d: i64| BigRational::new(BigInt::from(n), BigInt::from(d));
    let a = |n, d| Amount::new(big(n, d)).unwrap();
    let by = |v| By::new(v).unwrap();
    let mut g = Scaled::new(ScaledInputs { amount: a(3, 2), by: by(4) });
    assert_eq!(g.out(), &big(2, 1));
    assert_eq!(Amount::new(big(-1, 2)), Err(Amount::REFUSAL));
    assert!(Amount::new(big(0, 1)).is_ok());
    g.set_amount(a(i64::MAX, 7));
    g.set_by(by(8));
    assert_eq!(g.out(), &(big(i64::MAX, 7) * BigInt::from(8) / BigInt::from(3)));
    assert!(By::new(9).is_err());
    g.update(|i| {
        i.amount = a(3, 1);
        i.by = by(1);
    });
    assert_eq!(g.inputs().amount.get(), &big(3, 1));
    assert_eq!(g.out(), &big(1, 1));
}
