//! Targets for a choice of values of different Rust types (book section 12, OPEN_QUESTIONS
//! 48, `crates/graph/tests/list_forms_rust.rs`):
//!
//! ```text
//! one:    { x: Int32 & > 0 | Str, n: match x { i & Int32 => i + 1, s & Str => s.len } };
//! maybe:  { x: Int32 | Str | None, n: match x { i & Int32 => i, s & Str => s.len, None => -1 } };
//! Flag:   Int32 | Bool;
//! flags:  { xs: [Flag; _], n: xs.len, first: match xs { [x, .._] => x, _ => false } };
//! column: { xs: [Float64; <= 3] | [Str; _], n: xs.len, first: match xs { [x, .._] => x, _ => "none" } };
//! ```
//!
//! A choice of values is an `enum` with a variant for each kind of value, named for its type,
//! and one for each tag; a `match` on it is a Rust `match`. `[A | B; _]` is a `Vec` of such an
//! `enum`, a tag for each member; `[A; _] | [B; _]` is an `enum` of `Vec`s, one tag for the
//! whole list. Where the set says more than the Rust type (`> 0`, at most 3), the input is
//! a type of its own over the `enum` (`X`, `Xs`), whose `new` tests it for the variant
//! given; the two enums it wraps are then outside the structs' modules too. No struct has a
//! condition left.
//!
//! Each struct keeps its inputs once, as given. An output that is one cheap operation on them
//! (a `match` and a length, or a first member that is `Copy`) is worked out where it is read,
//! with no cell, so `one`, `maybe` and `flags` keep nothing else and `update` has nothing to
//! forget. `column`'s `first` is a text when the list is, lent by reference, so it is a cell
//! (a `OnceCell`: `Column` is `Send` but not `Sync`; a `Sync` one would have a
//! `std::sync::OnceLock`).

#![allow(unused_imports)]

use graph_runtime::Refusal;

pub use column::{Column, ColumnFirst, ColumnInputs, ColumnOutputs};
pub use flags::{Flag, Flags, FlagsInputs, FlagsOutputs};
pub use maybe::{Maybe, MaybeInputs, MaybeOutputs, MaybeX};
pub use one::{One, OneInputs, OneOutputs};

/// `one`'s `x`: one of several kinds of value.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum OneX {
    Int32(i32),
    Str(String),
}

/// `one`'s `x`: `Int32: > 0 | Str`, a number only above 0.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct X(OneX);
impl X {
    /// A value is refused when it is not in `Int32: > 0 | Str`.
    pub const REFUSAL: Refusal = Refusal::new("Int32: > 0 | Str", "", "an `Int32` that is not `> 0`", 1, 9);
    /// # Errors
    ///
    /// [`Self::REFUSAL`] when `v` is a number not above 0.
    pub fn new(v: OneX) -> Result<Self, Refusal> {
        match v {
            OneX::Int32(i) if i <= 0 => Err(Self::REFUSAL),
            _ => Ok(Self(v)),
        }
    }
    /// The value.
    pub const fn get(&self) -> &OneX {
        &self.0
    }
    /// The value, given back.
    pub fn into_inner(self) -> OneX {
        self.0
    }
}

/// `column`'s `xs`: all numbers or all texts, one tag for the whole list. The empty list is
/// in both; Rust may give it as either.
#[derive(Clone, Debug, PartialEq)]
pub enum ColumnXs {
    Float64(graph_std::VecList<f64>),
    Str(graph_std::VecList<String>),
}

/// `column`'s `xs`: `[Float64; <= 3] | [Str; _]`, at most three numbers.
#[derive(Clone, Debug, PartialEq)]
pub struct Xs(ColumnXs);
impl Xs {
    /// A value is refused when it is not in `[Float64; <= 3] | [Str; _]`.
    pub const REFUSAL: Refusal =
        Refusal::new("[Float64; <= 3] | [Str; _]", "", "more than three `Float64`s", 5, 10);
    /// # Errors
    ///
    /// [`Self::REFUSAL`] when `v` is more than three numbers.
    pub fn new(v: ColumnXs) -> Result<Self, Refusal> {
        match &v {
            ColumnXs::Float64(items) if items.len() > 3 => Err(Self::REFUSAL),
            _ => Ok(Self(v)),
        }
    }
    /// The value.
    pub const fn get(&self) -> &ColumnXs {
        &self.0
    }
    /// The value, given back.
    pub fn into_inner(self) -> ColumnXs {
        self.0
    }
}

// ================================================================ one: `(Int32: > 0) | Str`

mod one {
    use super::{OneX, X};
    use core::convert::Infallible;

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct OneInputs {
        pub x: X,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct OneOutputs {
        pub n: i64,
    }

    /// `n` is a `match` on `x`: nothing is kept but the inputs.
    #[derive(Clone, Debug)]
    pub struct One {
        inputs: OneInputs,
    }

    impl One {
        /// Nothing to test: `x` is of its set's type.
        #[must_use]
        pub const fn new(inputs: OneInputs) -> Self {
            Self { inputs }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &OneInputs {
            &self.inputs
        }

        /// Changes the inputs at once: nothing is kept that reads them.
        pub fn update(&mut self, f: impl FnOnce(&mut OneInputs)) {
            f(&mut self.inputs);
        }

        /// `update(|i| i.x = v)`.
        pub fn set_x(&mut self, v: X) {
            self.update(|i| i.x = v);
        }

        pub fn n(&self) -> i64 {
            match self.inputs.x.get() {
                OneX::Int32(i) => *i as i64 + 1,
                OneX::Str(text) => text.chars().count() as i64,
            }
        }

        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(&self) -> OneOutputs {
            OneOutputs { n: self.n() }
        }
    }

    graph_runtime::impl_graph!(One, OneInputs, OneOutputs, Infallible, ok);
}

// ================================================================ maybe: `Int32 | Str | None`

mod maybe {
    use core::convert::Infallible;

    /// One of several kinds of value, or none.
    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub enum MaybeX {
        Int32(i32),
        Str(String),
        None,
    }

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct MaybeInputs {
        pub x: MaybeX,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct MaybeOutputs {
        pub n: i64,
    }

    /// `n` is a `match` on `x`: nothing is kept but the inputs.
    #[derive(Clone, Debug)]
    pub struct Maybe {
        inputs: MaybeInputs,
    }

    impl Maybe {
        #[must_use]
        pub const fn new(inputs: MaybeInputs) -> Self {
            Self { inputs }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &MaybeInputs {
            &self.inputs
        }

        /// Changes the inputs at once: nothing is kept that reads them.
        pub fn update(&mut self, f: impl FnOnce(&mut MaybeInputs)) {
            f(&mut self.inputs);
        }

        /// `update(|i| i.x = v)`.
        pub fn set_x(&mut self, v: impl Into<MaybeX>) {
            self.update(|i| i.x = v.into());
        }

        pub fn n(&self) -> i64 {
            match &self.inputs.x {
                MaybeX::Int32(i) => *i as i64,
                MaybeX::Str(text) => text.chars().count() as i64,
                MaybeX::None => -1,
            }
        }

        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(&self) -> MaybeOutputs {
            MaybeOutputs { n: self.n() }
        }
    }

    graph_runtime::impl_graph!(Maybe, MaybeInputs, MaybeOutputs, Infallible, ok);
}

// ================================================================ flags: `[Int32 | Bool; _]`

mod flags {
    use core::convert::Infallible;
    use graph_std::VecList;

    /// A member: a number or a Bool (a tag for each member).
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Flag {
        Int32(i32),
        Bool(bool),
    }

    #[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
    pub struct FlagsInputs {
        pub xs: VecList<Flag>,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct FlagsOutputs {
        pub first: Flag,
        pub n: i64,
    }

    /// The outputs are the list's length and its first member: nothing is kept but the
    /// inputs.
    #[derive(Clone, Debug)]
    pub struct Flags {
        inputs: FlagsInputs,
    }

    impl Flags {
        #[must_use]
        pub const fn new(inputs: FlagsInputs) -> Self {
            Self { inputs }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &FlagsInputs {
            &self.inputs
        }

        /// Changes the inputs at once: nothing is kept that reads them.
        pub fn update(&mut self, f: impl FnOnce(&mut FlagsInputs)) {
            f(&mut self.inputs);
        }

        /// `update(|i| i.xs = v)`.
        pub fn set_xs(&mut self, v: impl Into<VecList<Flag>>) {
            self.update(|i| i.xs = v.into());
        }

        pub fn first(&self) -> Flag {
            match self.inputs.xs.as_slice() {
                [x, ..] => *x,
                [] => Flag::Bool(false),
            }
        }
        pub fn n(&self) -> i64 {
            self.inputs.xs.len() as i64
        }

        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(&self) -> FlagsOutputs {
            FlagsOutputs { first: self.first(), n: self.n() }
        }
    }

    graph_runtime::impl_graph!(Flags, FlagsInputs, FlagsOutputs, Infallible, ok);
}

// ================================================================ column: `[Float64; <= 3] | [Str; _]`

mod column {
    use super::{ColumnXs, Xs};
    use core::cell::OnceCell;
    use core::convert::Infallible;

    /// A member of either list.
    #[derive(Clone, Debug, PartialEq)]
    pub enum ColumnFirst {
        Float64(f64),
        Str(String),
    }

    #[derive(Clone, Debug, PartialEq)]
    pub struct ColumnInputs {
        pub xs: Xs,
    }

    #[derive(Clone, Debug, PartialEq)]
    pub struct ColumnOutputs {
        pub first: ColumnFirst,
        pub n: i64,
    }

    /// `first` is a cell, lent by reference; `n`, a length, is read from the list.
    #[derive(Clone, Debug)]
    pub struct Column {
        inputs: ColumnInputs,
        first: OnceCell<ColumnFirst>,
    }

    impl Column {
        /// Nothing to test: `xs` is of its set's type. Works nothing out.
        #[must_use]
        pub const fn new(inputs: ColumnInputs) -> Self {
            Self { inputs, first: OnceCell::new() }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &ColumnInputs {
            &self.inputs
        }

        /// Changes the inputs at once; another list forgets `first`.
        pub fn update(&mut self, f: impl FnOnce(&mut ColumnInputs)) {
            let old = self.inputs.clone();
            f(&mut self.inputs);
            if old.xs != self.inputs.xs {
                self.first.take();
            }
        }

        /// `update(|i| i.xs = v)`.
        pub fn set_xs(&mut self, v: Xs) {
            self.update(|i| i.xs = v);
        }

        pub fn first(&self) -> &ColumnFirst {
            self.first.get_or_init(|| match self.inputs.xs.get() {
                ColumnXs::Float64(items) => match items.as_slice() {
                    [x, ..] => ColumnFirst::Float64(*x),
                    [] => ColumnFirst::Str("none".into()),
                },
                ColumnXs::Str(items) => match items.as_slice() {
                    [x, ..] => ColumnFirst::Str(x.clone()),
                    [] => ColumnFirst::Str("none".into()),
                },
            })
        }

        pub fn n(&self) -> i64 {
            match self.inputs.xs.get() {
                ColumnXs::Float64(items) => items.len() as i64,
                ColumnXs::Str(items) => items.len() as i64,
            }
        }

        /// The outputs by value (each worked out if it is not yet).
        #[must_use]
        pub fn to_outputs(&self) -> ColumnOutputs {
            ColumnOutputs { first: self.first().clone(), n: self.n() }
        }
    }

    graph_runtime::impl_graph!(Column, ColumnInputs, ColumnOutputs, Infallible, ok, cells [first]);
}

// ================================================================ the scenarios

#[test]
fn a_choice_of_several_values_is_an_enum_matched_as_one() {
    let x = |v| X::new(v).unwrap();
    let mut g = One::new(OneInputs { x: x(OneX::Int32(4)) });
    assert_eq!(g.n(), 5);
    g.set_x(x(OneX::Str("abc".into())));
    assert_eq!(g.n(), 3);
    assert_eq!(X::new(OneX::Int32(0)), Err(X::REFUSAL));
    // another value with the same `n`: the same output, and it is the input now
    g.update(|i| i.x = x(OneX::Int32(2)));
    assert_eq!(g.n(), 3);
    assert_eq!(g.inputs().x.get(), &OneX::Int32(2));
    let mut m = Maybe::new(MaybeInputs { x: MaybeX::None });
    assert_eq!(m.n(), -1);
    m.set_x(MaybeX::Str("ab".into()));
    assert_eq!(m.n(), 2);
    m.update(|i| i.x = MaybeX::Int32(7));
    assert_eq!(m.n(), 7);
}

#[test]
fn a_list_whose_members_vary_is_a_vec_of_an_enum() {
    let xs = graph_std::VecList::from_vec(vec![Flag::Int32(1), Flag::Bool(true)]);
    let mut g = Flags::new(FlagsInputs { xs });
    assert_eq!(g.n(), 2);
    assert_eq!(g.first(), Flag::Int32(1));
    g.set_xs(graph_std::VecList::from_vec(vec![]));
    assert_eq!(g.first(), Flag::Bool(false));
    g.update(|i| i.xs = graph_std::VecList::from_vec(vec![Flag::Bool(true)]));
    assert_eq!(g.inputs().xs.as_slice(), [Flag::Bool(true)]);
    assert_eq!(g.first(), Flag::Bool(true));
}

#[test]
fn one_kind_for_the_whole_list_is_an_enum_of_vecs() {
    let xs = |v| Xs::new(v).unwrap();
    let mut g = Column::new(ColumnInputs { xs: xs(ColumnXs::Float64(graph_std::VecList::from_vec(vec![1.5, 2.0]))) });
    assert_eq!(g.n(), 2);
    assert_eq!(g.first(), &ColumnFirst::Float64(1.5));
    g.set_xs(xs(ColumnXs::Str(graph_std::VecList::from_vec(vec!["a".into()]))));
    assert_eq!(g.first(), &ColumnFirst::Str("a".into()));
    let four = graph_std::VecList::from_vec(vec![1.0; 4]);
    assert_eq!(Xs::new(ColumnXs::Float64(four)), Err(Xs::REFUSAL));
    // any number of texts
    let many = graph_std::VecList::from_vec(vec!["b".to_string(); 5]);
    g.update(|i| i.xs = xs(ColumnXs::Str(many)));
    assert_eq!((g.n(), g.first()), (5, &ColumnFirst::Str("b".into())));
}
