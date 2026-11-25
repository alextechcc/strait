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
//! condition left. A struct that reads its input through one value keeps the input as
//! given too, for `to_inputs`.

#![allow(unused_imports)]

use graph_runtime::Refusal;

pub use column::{Column, ColumnFirst, ColumnInputs, ColumnOutputs, ColumnSettled};
pub use flags::{Flag, Flags, FlagsInputs, FlagsOutputs, FlagsSettled};
pub use maybe::{Maybe, MaybeInputs, MaybeOutputs, MaybeSettled, MaybeX};
pub use one::{One, OneInputs, OneOutputs, OneSettled};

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

    /// Only `n` is read of `x`: the struct keeps it as `next_n` (and `x` as given, for
    /// `to_inputs`), and is stale exactly when it differs from `n`.
    #[derive(Clone, Debug)]
    pub struct One {
        x: X,
        n: i64,
        next_n: i64,
        n_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct OneSettled<'a> {
        g: &'a One,
    }

    fn n(x: &X) -> i64 {
        match x.get() {
            OneX::Int32(i) => *i as i64 + 1,
            OneX::Str(text) => text.chars().count() as i64,
        }
    }

    impl One {
        /// Nothing to test: `x` is of its set's type.
        #[must_use]
        pub fn new(inputs: OneInputs) -> Self {
            let n = n(&inputs.x);
            Self { x: inputs.x, n, next_n: n, n_changed: false }
        }

        /// The inputs the next `settle` works from.
        pub fn to_inputs(&self) -> OneInputs {
            OneInputs { x: self.x.clone() }
        }

        /// Changes the inputs at once, as their setters would.
        pub fn update(&mut self, f: impl FnOnce(&mut OneInputs)) {
            let mut next = self.to_inputs();
            f(&mut next);
            self.set_x(next.x);
        }

        /// Sets `x`; the next `settle` reports what it reaches.
        pub fn set_x(&mut self, v: X) {
            self.next_n = n(&v);
            self.x = v;
        }

        pub const fn is_stale(&self) -> bool {
            self.next_n != self.n
        }

        pub const fn settle(&mut self) -> OneSettled<'_> {
            self.n_changed = self.next_n != self.n;
            self.n = self.next_n;
            OneSettled { g: self }
        }

        /// The outputs of the last settle.
        pub const fn settled(&self) -> OneSettled<'_> {
            OneSettled { g: self }
        }
    }

    impl OneSettled<'_> {
        pub const fn n(self) -> i64 {
            self.g.n
        }
        pub const fn n_changed(self) -> bool {
            self.g.n_changed
        }
        #[must_use]
        pub const fn to_outputs(self) -> OneOutputs {
            OneOutputs { n: self.g.n }
        }
    }

    graph_runtime::impl_graph!(
        One, OneInputs, OneOutputs, OneSettled, Infallible, ok, Infallible, ok, view
    );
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

    /// `n` is kept as `next_n`, and `x` as given, for `to_inputs`.
    #[derive(Clone, Debug)]
    pub struct Maybe {
        x: MaybeX,
        n: i64,
        next_n: i64,
        n_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct MaybeSettled<'a> {
        g: &'a Maybe,
    }

    fn n(x: &MaybeX) -> i64 {
        match x {
            MaybeX::Int32(i) => *i as i64,
            MaybeX::Str(text) => text.chars().count() as i64,
            MaybeX::None => -1,
        }
    }

    impl Maybe {
        #[must_use]
        pub fn new(inputs: MaybeInputs) -> Self {
            let n = n(&inputs.x);
            Self { x: inputs.x, n, next_n: n, n_changed: false }
        }

        /// The inputs the next `settle` works from.
        pub fn to_inputs(&self) -> MaybeInputs {
            MaybeInputs { x: self.x.clone() }
        }

        /// Changes the inputs at once, as their setters would.
        pub fn update(&mut self, f: impl FnOnce(&mut MaybeInputs)) {
            let mut next = self.to_inputs();
            f(&mut next);
            self.set_x(next.x);
        }

        pub fn set_x(&mut self, v: impl Into<MaybeX>) {
            let v = v.into();
            self.next_n = n(&v);
            self.x = v;
        }

        pub const fn is_stale(&self) -> bool {
            self.next_n != self.n
        }

        pub const fn settle(&mut self) -> MaybeSettled<'_> {
            self.n_changed = self.next_n != self.n;
            self.n = self.next_n;
            MaybeSettled { g: self }
        }

        /// The outputs of the last settle.
        pub const fn settled(&self) -> MaybeSettled<'_> {
            MaybeSettled { g: self }
        }
    }

    impl MaybeSettled<'_> {
        pub const fn n(self) -> i64 {
            self.g.n
        }
        pub const fn n_changed(self) -> bool {
            self.g.n_changed
        }
        #[must_use]
        pub const fn to_outputs(self) -> MaybeOutputs {
            MaybeOutputs { n: self.g.n }
        }
    }

    graph_runtime::impl_graph!(
        Maybe, MaybeInputs, MaybeOutputs, MaybeSettled, Infallible, ok, Infallible, ok, view
    );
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

    /// The outputs are read from the list's length and first member, one step: kept as one
    /// `Copy` value, worked out from the list (kept as given) when asked.
    #[derive(Clone, Debug)]
    pub struct Flags {
        xs: VecList<Flag>,
        out: FlagsOutputs,
        first_changed: bool,
        n_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct FlagsSettled<'a> {
        g: &'a Flags,
    }

    fn outputs(xs: &VecList<Flag>) -> FlagsOutputs {
        let first = match xs.as_slice() {
            [x, ..] => *x,
            [] => Flag::Bool(false),
        };
        FlagsOutputs { first, n: xs.len() as i64 }
    }

    impl Flags {
        #[must_use]
        pub fn new(inputs: FlagsInputs) -> Self {
            let out = outputs(&inputs.xs);
            Self { xs: inputs.xs, out, first_changed: false, n_changed: false }
        }

        /// The inputs the next `settle` works from.
        pub fn to_inputs(&self) -> FlagsInputs {
            FlagsInputs { xs: self.xs.clone() }
        }

        /// Changes the inputs at once, as their setters would.
        pub fn update(&mut self, f: impl FnOnce(&mut FlagsInputs)) {
            let mut next = self.to_inputs();
            f(&mut next);
            self.set_xs(next.xs);
        }

        pub fn set_xs(&mut self, v: impl Into<VecList<Flag>>) {
            self.xs = v.into();
        }

        pub fn is_stale(&self) -> bool {
            outputs(&self.xs) != self.out
        }

        pub fn settle(&mut self) -> FlagsSettled<'_> {
            let next = outputs(&self.xs);
            self.first_changed = next.first != self.out.first;
            self.n_changed = next.n != self.out.n;
            self.out = next;
            FlagsSettled { g: self }
        }

        /// The outputs of the last settle.
        pub const fn settled(&self) -> FlagsSettled<'_> {
            FlagsSettled { g: self }
        }
    }

    impl FlagsSettled<'_> {
        pub const fn first(self) -> Flag {
            self.g.out.first
        }
        pub const fn first_changed(self) -> bool {
            self.g.first_changed
        }
        pub const fn n(self) -> i64 {
            self.g.out.n
        }
        pub const fn n_changed(self) -> bool {
            self.g.n_changed
        }
        #[must_use]
        pub const fn to_outputs(self) -> FlagsOutputs {
            self.g.out
        }
    }

    graph_runtime::impl_graph!(
        Flags, FlagsInputs, FlagsOutputs, FlagsSettled, Infallible, ok, Infallible, ok, view
    );
}

// ================================================================ column: `[Float64; <= 3] | [Str; _]`

mod column {
    use super::{ColumnXs, Xs};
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

    /// `first` and `n` of the list given are kept as `next_…`, and the list as given, for
    /// `to_inputs`.
    #[derive(Clone, Debug)]
    pub struct Column {
        xs: Xs,
        first: ColumnFirst,
        n: i64,
        next_first: ColumnFirst,
        next_n: i64,
        first_changed: bool,
        n_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct ColumnSettled<'a> {
        g: &'a Column,
    }

    fn first(xs: &Xs) -> ColumnFirst {
        match xs.get() {
            ColumnXs::Float64(items) => match items.as_slice() {
                [x, ..] => ColumnFirst::Float64(*x),
                [] => ColumnFirst::Str("none".into()),
            },
            ColumnXs::Str(items) => match items.as_slice() {
                [x, ..] => ColumnFirst::Str(x.clone()),
                [] => ColumnFirst::Str("none".into()),
            },
        }
    }

    fn n(xs: &Xs) -> i64 {
        match xs.get() {
            ColumnXs::Float64(items) => items.len() as i64,
            ColumnXs::Str(items) => items.len() as i64,
        }
    }

    impl Column {
        /// Nothing to test: `xs` is of its set's type.
        #[must_use]
        pub fn new(inputs: ColumnInputs) -> Self {
            let (first, n) = (first(&inputs.xs), n(&inputs.xs));
            Self {
                xs: inputs.xs,
                next_first: first.clone(),
                first,
                next_n: n,
                n,
                first_changed: false,
                n_changed: false,
            }
        }

        /// The inputs the next `settle` works from.
        pub fn to_inputs(&self) -> ColumnInputs {
            ColumnInputs { xs: self.xs.clone() }
        }

        /// Changes the inputs at once, as their setters would.
        pub fn update(&mut self, f: impl FnOnce(&mut ColumnInputs)) {
            let mut next = self.to_inputs();
            f(&mut next);
            self.set_xs(next.xs);
        }

        /// Sets `xs`; the next `settle` reports what it reaches.
        pub fn set_xs(&mut self, v: Xs) {
            self.next_first = first(&v);
            self.next_n = n(&v);
            self.xs = v;
        }

        pub fn is_stale(&self) -> bool {
            self.next_first != self.first || self.next_n != self.n
        }

        pub fn settle(&mut self) -> ColumnSettled<'_> {
            self.first_changed = self.next_first != self.first;
            if self.first_changed {
                self.first = self.next_first.clone();
            }
            self.n_changed = self.next_n != self.n;
            self.n = self.next_n;
            ColumnSettled { g: self }
        }

        /// The outputs of the last settle.
        pub const fn settled(&self) -> ColumnSettled<'_> {
            ColumnSettled { g: self }
        }
    }

    impl<'a> ColumnSettled<'a> {
        pub const fn first(self) -> &'a ColumnFirst {
            &self.g.first
        }
        pub const fn first_changed(self) -> bool {
            self.g.first_changed
        }
        pub const fn n(self) -> i64 {
            self.g.n
        }
        pub const fn n_changed(self) -> bool {
            self.g.n_changed
        }
        #[must_use]
        pub fn to_outputs(self) -> ColumnOutputs {
            ColumnOutputs { first: self.g.first.clone(), n: self.g.n }
        }
    }

    graph_runtime::impl_graph!(
        Column, ColumnInputs, ColumnOutputs, ColumnSettled, Infallible, ok, Infallible, ok,
        view
    );
}

// ================================================================ the scenarios

#[test]
fn a_choice_of_several_values_is_an_enum_matched_as_one() {
    let x = |v| X::new(v).unwrap();
    let mut g = One::new(OneInputs { x: x(OneX::Int32(4)) });
    assert_eq!(g.settle().n(), 5);
    g.set_x(x(OneX::Str("abc".into())));
    assert_eq!(g.settle().n(), 3);
    assert_eq!(X::new(OneX::Int32(0)), Err(X::REFUSAL));
    // another value with the same `n`: nothing to do, but it is the input now
    g.update(|i| i.x = x(OneX::Int32(2)));
    assert!(!g.is_stale());
    assert_eq!(g.to_inputs().x.get(), &OneX::Int32(2));
    let mut m = Maybe::new(MaybeInputs { x: MaybeX::None });
    assert_eq!(m.settle().n(), -1);
    m.set_x(MaybeX::Str("ab".into()));
    assert_eq!(m.settle().n(), 2);
    m.update(|i| i.x = MaybeX::Int32(7));
    assert_eq!(m.settle().n(), 7);
}

#[test]
fn a_list_whose_members_vary_is_a_vec_of_an_enum() {
    let xs = graph_std::VecList::from_vec(vec![Flag::Int32(1), Flag::Bool(true)]);
    let mut g = Flags::new(FlagsInputs { xs });
    let s = g.settle();
    assert_eq!(s.n(), 2);
    assert_eq!(s.first(), Flag::Int32(1));
    g.set_xs(graph_std::VecList::from_vec(vec![]));
    assert_eq!(g.settle().first(), Flag::Bool(false));
    g.update(|i| i.xs = graph_std::VecList::from_vec(vec![Flag::Bool(true)]));
    assert_eq!(g.to_inputs().xs.as_slice(), [Flag::Bool(true)]);
    assert_eq!(g.settle().first(), Flag::Bool(true));
}

#[test]
fn one_kind_for_the_whole_list_is_an_enum_of_vecs() {
    let xs = |v| Xs::new(v).unwrap();
    let mut g = Column::new(ColumnInputs { xs: xs(ColumnXs::Float64(graph_std::VecList::from_vec(vec![1.5, 2.0]))) });
    let s = g.settle();
    assert_eq!(s.n(), 2);
    assert_eq!(s.first(), &ColumnFirst::Float64(1.5));
    g.set_xs(xs(ColumnXs::Str(graph_std::VecList::from_vec(vec!["a".into()]))));
    assert_eq!(g.settle().first(), &ColumnFirst::Str("a".into()));
    let four = graph_std::VecList::from_vec(vec![1.0; 4]);
    assert_eq!(Xs::new(ColumnXs::Float64(four)), Err(Xs::REFUSAL));
    // any number of texts
    let many = graph_std::VecList::from_vec(vec!["b".to_string(); 5]);
    g.update(|i| i.xs = xs(ColumnXs::Str(many)));
    assert_eq!(g.settle().n(), 5);
}
