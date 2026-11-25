//! Targets for the Rust forms of sets of lists (book section 12, OPEN_QUESTIONS 48,
//! `crates/graph/tests/list_forms_rust.rs`):
//!
//! ```text
//! tagged: { p: [Str, Int32 & > 0], label: p[0], after: p[1] + 1 };
//! pairs:  { xs: [Int32 & > 0, Str; <= 3], n: xs.len };
//! shapes: { xs: [Int32; _], alternating: xs is [Int32 & > 0, Int32 & < 0; _],
//!           has_zero: xs is [.._, 0, .._] };
//! ```
//!
//! A list of fixed positions is a tuple, read by position; a repeating group is a `Vec` of
//! tuples, so no half group can be given, and the language's flat `len` is the groups times
//! the group's length; a set made of parts is tested by its automaton, one pass over the
//! members, each member asked once which member sets it is in.
//!
//! `tagged`'s `p` and `pairs`' `xs` are sets narrower than their Rust types, so each is a
//! type of its own that only its `new` makes (`P`, `Xs`): the tests that were the doors.
//! Neither struct has a condition left. A struct that reads its list only through a value
//! that is one step to work out (`pairs`' `n`, `ends`' `both`) keeps the list, for
//! `to_inputs`, and works the value out when asked whether it is stale.

#![allow(unused_imports)]

use graph_runtime::Refusal;

/// `tagged`'s `p`: `[Str, Int32: > 0]`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct P((String, i32));
impl P {
    /// A value is refused when it is not in `[Str, Int32: > 0]`.
    pub const REFUSAL: Refusal = Refusal::new("[Str, Int32: > 0]", "", "`p[1] > 0` does not hold", 1, 10);
    /// # Errors
    ///
    /// [`Self::REFUSAL`] when `v.1 <= 0`.
    pub fn new(v: (String, i32)) -> Result<Self, Refusal> {
        if v.1 > 0 {
            Ok(Self(v))
        } else {
            Err(Self::REFUSAL)
        }
    }
    /// The value.
    pub const fn get(&self) -> &(String, i32) {
        &self.0
    }
    /// The value, given back.
    pub fn into_inner(self) -> (String, i32) {
        self.0
    }
}

/// `pairs`' `xs`: `[Int32: > 0, Str; <= 3]`, at most three groups.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct Xs(graph_std::VecList<(i32, String)>);
impl Xs {
    /// A value is refused when it is not in `[Int32: > 0, Str; <= 3]`.
    pub const REFUSAL: Refusal = Refusal::new(
        "[Int32: > 0, Str; <= 3]",
        "",
        "more than three groups, or a group's `Int32: > 0` does not hold",
        2,
        10,
    );
    /// # Errors
    ///
    /// [`Self::REFUSAL`] when `v` has more than three groups or a group's number is not
    /// above 0.
    pub fn new(v: graph_std::VecList<(i32, String)>) -> Result<Self, Refusal> {
        if v.len() <= 3 && v.iter().all(|g| g.0 > 0) {
            Ok(Self(v))
        } else {
            Err(Self::REFUSAL)
        }
    }
    /// The groups.
    pub const fn get(&self) -> &graph_std::VecList<(i32, String)> {
        &self.0
    }
    /// The groups, given back.
    pub fn into_inner(self) -> graph_std::VecList<(i32, String)> {
        self.0
    }
}

pub use pairs::{Pairs, PairsInputs, PairsOutputs, PairsSettled};
pub use shapes::{Shapes, ShapesInputs, ShapesOutputs, ShapesSettled};
pub use ends::{Ends, EndsInputs, EndsOutputs, EndsSettled};
pub use tagged::{Tagged, TaggedInputs, TaggedOutputs, TaggedSettled};

// ================================================================ tagged: a tuple

mod tagged {
    use super::P;
    use core::convert::Infallible;

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct TaggedInputs {
        pub p: P,
    }

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct TaggedOutputs {
        pub after: i64,
        pub label: String,
    }

    #[derive(Clone, Debug)]
    pub struct Tagged {
        p: P,
        after: i64,
        label: String,
        stale: bool,
        after_changed: bool,
        label_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct TaggedSettled<'a> {
        g: &'a Tagged,
    }

    impl Tagged {
        /// Nothing to test: `p` is of its set's type.
        #[must_use]
        pub fn new(inputs: TaggedInputs) -> Self {
            let p = inputs.p;
            let after = p.get().1 as i64 + 1;
            let label = p.get().0.clone();
            Self { p, after, label, stale: false, after_changed: false, label_changed: false }
        }

        /// The inputs the next `settle` works from.
        pub fn to_inputs(&self) -> TaggedInputs {
            TaggedInputs { p: self.p.clone() }
        }

        /// Changes the inputs at once, as their setters would.
        pub fn update(&mut self, f: impl FnOnce(&mut TaggedInputs)) {
            let mut next = self.to_inputs();
            f(&mut next);
            self.set_p(next.p);
        }

        /// Sets `p`; the next `settle` reports what it reaches.
        pub fn set_p(&mut self, v: P) {
            if self.p != v {
                self.p = v;
                self.stale = true;
            }
        }

        pub const fn is_stale(&self) -> bool {
            self.stale
        }

        pub fn settle(&mut self) -> TaggedSettled<'_> {
            self.after_changed = false;
            self.label_changed = false;
            if self.stale {
                let (label, n) = self.p.get();
                let after = *n as i64 + 1;
                self.after_changed = self.after != after;
                self.after = after;
                self.label_changed = self.label != *label;
                if self.label_changed {
                    self.label.clone_from(label);
                }
                self.stale = false;
            }
            TaggedSettled { g: self }
        }

        /// The outputs of the last settle.
        pub const fn settled(&self) -> TaggedSettled<'_> {
            TaggedSettled { g: self }
        }
    }

    impl<'a> TaggedSettled<'a> {
        pub const fn after(self) -> i64 {
            self.g.after
        }
        pub const fn after_changed(self) -> bool {
            self.g.after_changed
        }
        pub const fn label(self) -> &'a str {
            self.g.label.as_str()
        }
        pub const fn label_changed(self) -> bool {
            self.g.label_changed
        }
        #[must_use]
        pub fn to_outputs(self) -> TaggedOutputs {
            TaggedOutputs { after: self.g.after, label: self.g.label.clone() }
        }
    }

    graph_runtime::impl_graph!(
        Tagged, TaggedInputs, TaggedOutputs, TaggedSettled, Infallible, ok, Infallible, ok,
        view
    );
}

// ================================================================ pairs: a Vec of groups

mod pairs {
    use super::Xs;
    use core::convert::Infallible;

    #[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
    pub struct PairsInputs {
        pub xs: Xs,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct PairsOutputs {
        pub n: i32,
    }

    /// Only the flat `len` is read, which is one step from the list: the struct keeps the
    /// list (for `to_inputs`) and is stale exactly when its `n` differs.
    #[derive(Clone, Debug)]
    pub struct Pairs {
        xs: Xs,
        n: i32,
        n_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct PairsSettled<'a> {
        g: &'a Pairs,
    }

    /// At most three groups of two.
    fn n(xs: &Xs) -> i32 {
        xs.get().len() as i32 * 2
    }

    impl Pairs {
        /// Nothing to test: `xs` is of its set's type.
        #[must_use]
        pub fn new(inputs: PairsInputs) -> Self {
            let n = n(&inputs.xs);
            Self { xs: inputs.xs, n, n_changed: false }
        }

        /// The inputs the next `settle` works from.
        pub fn to_inputs(&self) -> PairsInputs {
            PairsInputs { xs: self.xs.clone() }
        }

        /// Changes the inputs at once, as their setters would.
        pub fn update(&mut self, f: impl FnOnce(&mut PairsInputs)) {
            let mut next = self.to_inputs();
            f(&mut next);
            self.set_xs(next.xs);
        }

        /// Sets `xs`; the next `settle` reports what it reaches.
        pub fn set_xs(&mut self, v: Xs) {
            self.xs = v;
        }

        pub fn is_stale(&self) -> bool {
            n(&self.xs) != self.n
        }

        pub fn settle(&mut self) -> PairsSettled<'_> {
            let n = n(&self.xs);
            self.n_changed = n != self.n;
            self.n = n;
            PairsSettled { g: self }
        }

        /// The outputs of the last settle.
        pub const fn settled(&self) -> PairsSettled<'_> {
            PairsSettled { g: self }
        }
    }

    impl PairsSettled<'_> {
        pub const fn n(self) -> i32 {
            self.g.n
        }
        pub const fn n_changed(self) -> bool {
            self.g.n_changed
        }
        #[must_use]
        pub const fn to_outputs(self) -> PairsOutputs {
            PairsOutputs { n: self.g.n }
        }
    }

    graph_runtime::impl_graph!(
        Pairs, PairsInputs, PairsOutputs, PairsSettled, Infallible, ok, Infallible, ok, view
    );
}

// ================================================================ shapes: automata as it runs

mod shapes {
    use core::convert::Infallible;
    use graph_std::VecList;

    #[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
    pub struct ShapesInputs {
        pub xs: VecList<i32>,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct ShapesOutputs {
        pub alternating: bool,
        pub has_zero: bool,
    }

    #[derive(Clone, Debug)]
    pub struct Shapes {
        xs: VecList<i32>,
        alternating: bool,
        has_zero: bool,
        stale: bool,
        alternating_changed: bool,
        has_zero_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct ShapesSettled<'a> {
        g: &'a Shapes,
    }

    /// `[Int32: > 0, Int32: < 0; _]`: a positive member, then a negative one, again.
    fn alternating(xs: &VecList<i32>) -> bool {
        let mut want_positive = true;
        for x in xs.as_slice() {
            let ok = if want_positive { *x > 0 } else { *x < 0 };
            if !ok {
                return false;
            }
            want_positive = !want_positive;
        }
        want_positive
    }

    /// `[.._, 0, .._]`: some member is 0.
    fn has_zero(xs: &VecList<i32>) -> bool {
        xs.as_slice().contains(&0)
    }

    impl Shapes {
        #[must_use]
        pub fn new(inputs: ShapesInputs) -> Self {
            let xs = inputs.xs;
            let alternating = alternating(&xs);
            let has_zero = has_zero(&xs);
            Self {
                xs,
                alternating,
                has_zero,
                stale: false,
                alternating_changed: false,
                has_zero_changed: false,
            }
        }

        /// The inputs the next `settle` works from.
        pub fn to_inputs(&self) -> ShapesInputs {
            ShapesInputs { xs: self.xs.clone() }
        }

        /// Changes the inputs at once, as their setters would.
        pub fn update(&mut self, f: impl FnOnce(&mut ShapesInputs)) {
            let mut next = self.to_inputs();
            f(&mut next);
            self.set_xs(next.xs);
        }

        pub fn set_xs(&mut self, v: impl Into<VecList<i32>>) {
            let v = v.into();
            if self.xs != v {
                self.xs = v;
                self.stale = true;
            }
        }

        pub const fn is_stale(&self) -> bool {
            self.stale
        }

        pub fn settle(&mut self) -> ShapesSettled<'_> {
            self.alternating_changed = false;
            self.has_zero_changed = false;
            if self.stale {
                let a = alternating(&self.xs);
                self.alternating_changed = self.alternating != a;
                self.alternating = a;
                let z = has_zero(&self.xs);
                self.has_zero_changed = self.has_zero != z;
                self.has_zero = z;
                self.stale = false;
            }
            ShapesSettled { g: self }
        }

        /// The outputs of the last settle.
        pub const fn settled(&self) -> ShapesSettled<'_> {
            ShapesSettled { g: self }
        }
    }

    impl ShapesSettled<'_> {
        pub const fn alternating(self) -> bool {
            self.g.alternating
        }
        pub const fn alternating_changed(self) -> bool {
            self.g.alternating_changed
        }
        pub const fn has_zero(self) -> bool {
            self.g.has_zero
        }
        pub const fn has_zero_changed(self) -> bool {
            self.g.has_zero_changed
        }
        #[must_use]
        pub const fn to_outputs(self) -> ShapesOutputs {
            ShapesOutputs { alternating: self.g.alternating, has_zero: self.g.has_zero }
        }
    }

    graph_runtime::impl_graph!(
        Shapes, ShapesInputs, ShapesOutputs, ShapesSettled, Infallible, ok, Infallible, ok, view
    );
}

// ================================================================ ends: `..` before the end

/// `ends: { xs: [Int32; _], both: match xs { [a, ..m, b] => a + b + m.len, _ => 0 } }`:
/// the first and last members read in place, the middle only for its length.
mod ends {
    use core::convert::Infallible;
    use graph_std::VecList;

    #[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
    pub struct EndsInputs {
        pub xs: VecList<i32>,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct EndsOutputs {
        pub both: i128,
    }

    /// `both` is one step from the list (its ends and its length): the struct keeps the list
    /// (for `to_inputs`) and is stale exactly when its `both` differs.
    #[derive(Clone, Debug)]
    pub struct Ends {
        xs: VecList<i32>,
        both: i128,
        both_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct EndsSettled<'a> {
        g: &'a Ends,
    }

    fn both(xs: &VecList<i32>) -> i128 {
        match xs.as_slice() {
            [a, m @ .., b] => *a as i128 + *b as i128 + m.len() as i128,
            _ => 0,
        }
    }

    impl Ends {
        #[must_use]
        pub fn new(inputs: EndsInputs) -> Self {
            let both = both(&inputs.xs);
            Self { xs: inputs.xs, both, both_changed: false }
        }
        /// The inputs the next `settle` works from.
        pub fn to_inputs(&self) -> EndsInputs {
            EndsInputs { xs: self.xs.clone() }
        }
        /// Changes the inputs at once, as their setters would.
        pub fn update(&mut self, f: impl FnOnce(&mut EndsInputs)) {
            let mut next = self.to_inputs();
            f(&mut next);
            self.set_xs(next.xs);
        }
        pub fn set_xs(&mut self, v: impl Into<VecList<i32>>) {
            self.xs = v.into();
        }
        pub fn is_stale(&self) -> bool {
            both(&self.xs) != self.both
        }
        pub fn settle(&mut self) -> EndsSettled<'_> {
            let both = both(&self.xs);
            self.both_changed = both != self.both;
            self.both = both;
            EndsSettled { g: self }
        }
        /// The outputs of the last settle.
        pub const fn settled(&self) -> EndsSettled<'_> {
            EndsSettled { g: self }
        }
    }

    impl EndsSettled<'_> {
        pub const fn both(self) -> i128 {
            self.g.both
        }
        pub const fn both_changed(self) -> bool {
            self.g.both_changed
        }
        #[must_use]
        pub const fn to_outputs(self) -> EndsOutputs {
            EndsOutputs { both: self.g.both }
        }
    }

    graph_runtime::impl_graph!(Ends, EndsInputs, EndsOutputs, EndsSettled, Infallible, ok, Infallible, ok, view);
}

// ================================================================ the scenarios

#[test]
fn a_list_from_rust_is_taken_apart_from_both_ends() {
    let mut g = Ends::new(EndsInputs { xs: graph_std::VecList::from_vec(vec![10, 1, 1, 20]) });
    assert_eq!(g.settle().both(), 32);
    g.set_xs(graph_std::VecList::from_vec(vec![5]));
    assert_eq!(g.settle().both(), 0);
}

#[test]
fn a_list_of_fixed_positions_is_a_tuple() {
    let mut g = Tagged::new(TaggedInputs { p: P::new(("a".to_string(), 4)).unwrap() });
    let s = g.settle();
    assert_eq!(s.label(), "a");
    assert_eq!(s.after(), 5);
    assert_eq!(P::new(("b".to_string(), 0)), Err(P::REFUSAL));
    g.update(|i| i.p = P::new(("b".to_string(), 1)).unwrap());
    let s = g.settle();
    assert_eq!((s.label(), s.after()), ("b", 2));
}

#[test]
fn a_repeating_group_is_a_vec_of_tuples() {
    let xs = graph_std::VecList::from_vec(vec![(1, "a".to_string()), (2, "b".to_string())]);
    let mut g = Pairs::new(PairsInputs { xs: Xs::new(xs).unwrap() });
    assert_eq!(g.settle().n(), 4);
    assert!(Xs::new(graph_std::VecList::from_vec(vec![(0, "a".to_string())])).is_err());
    let four = (1..=4).map(|i| (i, i.to_string())).collect::<Vec<_>>();
    assert_eq!(Xs::new(graph_std::VecList::from_vec(four)), Err(Xs::REFUSAL));
    // another list of the same length: nothing to do, though the list is kept as given
    let other = Xs::new(graph_std::VecList::from_vec(vec![(7, "x".to_string()), (8, "y".to_string())])).unwrap();
    g.update(|i| i.xs = other.clone());
    assert!(!g.is_stale());
    assert_eq!(g.to_inputs().xs, other);
}

#[test]
fn a_set_made_of_parts_is_tested_in_one_pass() {
    let mut g = Shapes::new(ShapesInputs { xs: graph_std::VecList::from_vec(vec![1, -1, 2, -5]) });
    let s = g.settle();
    assert!(s.alternating() && !s.has_zero());
    g.set_xs(graph_std::VecList::from_vec(vec![1, -1, 0]));
    let s = g.settle();
    assert!(!s.alternating() && s.has_zero());
}

#[test]
fn an_update_gives_the_list_anew() {
    let mut g = Shapes::new(ShapesInputs::default());
    g.update(|i| i.xs = graph_std::VecList::from_vec(vec![0]));
    assert!(g.settle().has_zero());
    let mut e = Ends::new(EndsInputs::default());
    e.update(|i| i.xs = graph_std::VecList::from_vec(vec![1, 9]));
    assert_eq!(e.to_inputs().xs.as_slice(), [1, 9]);
    assert_eq!(e.settle().both(), 10);
}
