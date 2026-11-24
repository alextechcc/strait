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
//! whole list. What the Rust type cannot say (`> 0`, at most 3) is tested at the door, for
//! the variant given.

#![allow(unused_imports)]

use graph_runtime::Mismatch;

pub use column::{Column, ColumnFirst, ColumnInputs, ColumnOutputs, ColumnSettled, ColumnXs};
pub use flags::{Flag, Flags, FlagsInputs, FlagsOutputs, FlagsSettled};
pub use maybe::{Maybe, MaybeInputs, MaybeOutputs, MaybeSettled, MaybeX};
pub use one::{One, OneInputs, OneOutputs, OneSettled, OneX};

// ================================================================ one: `(Int32: > 0) | Str`

mod one {
    use super::Mismatch;
    use core::convert::Infallible;

    /// One of several kinds of value.
    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub enum OneX {
        Int32(i32),
        Str(String),
    }

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct OneInputs {
        pub x: OneX,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct OneOutputs {
        pub n: i64,
    }

    /// Only `n` is read of `x`: the struct keeps it, not `x`.
    #[derive(Clone, Debug)]
    pub struct One {
        n: i64,
        next_n: i64,
        n_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct OneSettled<'a> {
        g: &'a One,
    }

    fn door_x(x: &OneX) -> bool {
        match x {
            OneX::Int32(i) => *i >= 1,
            OneX::Str(_) => true,
        }
    }

    fn n(x: &OneX) -> i64 {
        match x {
            OneX::Int32(i) => *i as i64 + 1,
            OneX::Str(text) => text.chars().count() as i64,
        }
    }

    impl One {
        /// `x` is not in its set.
        pub const X_NOT_IN_SET: Mismatch = Mismatch::at(1, 9);

        /// # Errors
        ///
        /// [`Self::X_NOT_IN_SET`] when `x` is not in its set.
        pub fn new(inputs: OneInputs) -> Result<Self, Mismatch> {
            if !door_x(&inputs.x) {
                return Err(Self::X_NOT_IN_SET);
            }
            let n = n(&inputs.x);
            Ok(Self { n, next_n: n, n_changed: false })
        }

        /// # Errors
        ///
        /// [`Self::X_NOT_IN_SET`] when `x` is not in its set; the struct keeps the old `x`.
        pub fn set_x(&mut self, v: impl Into<OneX>) -> Result<(), Mismatch> {
            let v = v.into();
            if !door_x(&v) {
                return Err(Self::X_NOT_IN_SET);
            }
            self.next_n = n(&v);
            Ok(())
        }

        pub fn is_stale(&self) -> bool {
            self.next_n != self.n
        }

        pub fn settle(&mut self) -> OneSettled<'_> {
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
        pub fn to_outputs(self) -> OneOutputs {
            OneOutputs { n: self.g.n }
        }
    }

    graph_runtime::impl_graph!(
        One, OneInputs, OneOutputs, OneSettled, Mismatch, result, Infallible, ok, view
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

    #[derive(Clone, Debug)]
    pub struct Maybe {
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
            Self { n, next_n: n, n_changed: false }
        }

        pub fn set_x(&mut self, v: impl Into<MaybeX>) {
            self.next_n = n(&v.into());
        }

        pub fn is_stale(&self) -> bool {
            self.next_n != self.n
        }

        pub fn settle(&mut self) -> MaybeSettled<'_> {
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
        pub fn to_outputs(self) -> MaybeOutputs {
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

    /// The outputs are read from the list's length and first member: kept as one `Copy`
    /// value, worked out when the list is given.
    #[derive(Clone, Debug)]
    pub struct Flags {
        next: FlagsOutputs,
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
            Self { next: out, out, first_changed: false, n_changed: false }
        }

        pub fn set_xs(&mut self, v: impl Into<VecList<Flag>>) {
            self.next = outputs(&v.into());
        }

        pub fn is_stale(&self) -> bool {
            self.next != self.out
        }

        pub fn settle(&mut self) -> FlagsSettled<'_> {
            self.first_changed = self.next.first != self.out.first;
            self.n_changed = self.next.n != self.out.n;
            self.out = self.next;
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
    use super::Mismatch;
    use core::convert::Infallible;
    use graph_std::VecList;

    /// All numbers or all texts: one tag for the whole list. The empty list is in both; Rust
    /// may give it as either.
    #[derive(Clone, Debug, PartialEq)]
    pub enum ColumnXs {
        Float64(VecList<f64>),
        Str(VecList<String>),
    }

    /// A member of either list.
    #[derive(Clone, Debug, PartialEq)]
    pub enum ColumnFirst {
        Float64(f64),
        Str(String),
    }

    #[derive(Clone, Debug, PartialEq)]
    pub struct ColumnInputs {
        pub xs: ColumnXs,
    }

    #[derive(Clone, Debug, PartialEq)]
    pub struct ColumnOutputs {
        pub first: ColumnFirst,
        pub n: i64,
    }

    #[derive(Clone, Debug)]
    pub struct Column {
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

    fn door_xs(xs: &ColumnXs) -> bool {
        match xs {
            ColumnXs::Float64(items) => items.len() <= 3,
            ColumnXs::Str(_) => true,
        }
    }

    fn first(xs: &ColumnXs) -> ColumnFirst {
        match xs {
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

    fn n(xs: &ColumnXs) -> i64 {
        match xs {
            ColumnXs::Float64(items) => items.len() as i64,
            ColumnXs::Str(items) => items.len() as i64,
        }
    }

    impl Column {
        /// `xs` is not in its set.
        pub const XS_NOT_IN_SET: Mismatch = Mismatch::at(5, 10);

        /// # Errors
        ///
        /// [`Self::XS_NOT_IN_SET`] when `xs` is not in its set.
        pub fn new(inputs: ColumnInputs) -> Result<Self, Mismatch> {
            if !door_xs(&inputs.xs) {
                return Err(Self::XS_NOT_IN_SET);
            }
            let (first, n) = (first(&inputs.xs), n(&inputs.xs));
            Ok(Self {
                next_first: first.clone(),
                first,
                next_n: n,
                n,
                first_changed: false,
                n_changed: false,
            })
        }

        /// # Errors
        ///
        /// [`Self::XS_NOT_IN_SET`] when `xs` is not in its set; the struct keeps the old `xs`.
        pub fn set_xs(&mut self, v: impl Into<ColumnXs>) -> Result<(), Mismatch> {
            let v = v.into();
            if !door_xs(&v) {
                return Err(Self::XS_NOT_IN_SET);
            }
            self.next_first = first(&v);
            self.next_n = n(&v);
            Ok(())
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
        Column, ColumnInputs, ColumnOutputs, ColumnSettled, Mismatch, result, Infallible, ok,
        view
    );
}

// ================================================================ the scenarios

#[test]
fn a_choice_of_several_values_is_an_enum_matched_as_one() {
    let mut g = One::new(OneInputs { x: OneX::Int32(4) }).unwrap();
    assert_eq!(g.settle().n(), 5);
    g.set_x(OneX::Str("abc".into())).unwrap();
    assert_eq!(g.settle().n(), 3);
    assert!(g.set_x(OneX::Int32(0)).is_err());
    let mut m = Maybe::new(MaybeInputs { x: MaybeX::None });
    assert_eq!(m.settle().n(), -1);
    m.set_x(MaybeX::Str("ab".into()));
    assert_eq!(m.settle().n(), 2);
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
}

#[test]
fn one_kind_for_the_whole_list_is_an_enum_of_vecs() {
    let xs = ColumnXs::Float64(graph_std::VecList::from_vec(vec![1.5, 2.0]));
    let mut g = Column::new(ColumnInputs { xs }).unwrap();
    let s = g.settle();
    assert_eq!(s.n(), 2);
    assert_eq!(s.first(), &ColumnFirst::Float64(1.5));
    g.set_xs(ColumnXs::Str(graph_std::VecList::from_vec(vec!["a".into()]))).unwrap();
    assert_eq!(g.settle().first(), &ColumnFirst::Str("a".into()));
    let four = graph_std::VecList::from_vec(vec![1.0; 4]);
    assert!(g.set_xs(ColumnXs::Float64(four)).is_err());
}
