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

#![allow(unused_imports)]

use graph_runtime::Mismatch;

pub use pairs::{Pairs, PairsInputs, PairsOutputs, PairsSettled};
pub use shapes::{Shapes, ShapesInputs, ShapesOutputs, ShapesSettled};
pub use ends::{Ends, EndsInputs, EndsOutputs, EndsSettled};
pub use tagged::{Tagged, TaggedInputs, TaggedOutputs, TaggedSettled};

// ================================================================ tagged: a tuple

mod tagged {
    use super::Mismatch;
    use core::convert::Infallible;

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct TaggedInputs {
        pub p: (String, i32),
    }

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct TaggedOutputs {
        pub after: i64,
        pub label: String,
    }

    #[derive(Clone, Debug)]
    pub struct Tagged {
        p: (String, i32),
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

    fn door_p(p: &(String, i32)) -> bool {
        p.1 >= 1
    }

    impl Tagged {
        /// `p` is not in its set.
        pub const P_NOT_IN_SET: Mismatch = Mismatch::at(1, 10);

        /// # Errors
        ///
        /// [`Self::P_NOT_IN_SET`] when `p` is not in its set.
        pub fn new(inputs: TaggedInputs) -> Result<Self, Mismatch> {
            if !door_p(&inputs.p) {
                return Err(Self::P_NOT_IN_SET);
            }
            let p = inputs.p;
            let after = p.1 as i64 + 1;
            let label = p.0.clone();
            Ok(Self { p, after, label, stale: false, after_changed: false, label_changed: false })
        }

        /// # Errors
        ///
        /// [`Self::P_NOT_IN_SET`] when `p` is not in its set; the struct keeps the old `p`.
        pub fn set_p(&mut self, v: impl Into<(String, i32)>) -> Result<(), Mismatch> {
            let v = v.into();
            if !door_p(&v) {
                return Err(Self::P_NOT_IN_SET);
            }
            if self.p != v {
                self.p = v;
                self.stale = true;
            }
            Ok(())
        }

        pub const fn is_stale(&self) -> bool {
            self.stale
        }

        pub fn settle(&mut self) -> TaggedSettled<'_> {
            self.after_changed = false;
            self.label_changed = false;
            if self.stale {
                let after = self.p.1 as i64 + 1;
                self.after_changed = self.after != after;
                self.after = after;
                self.label_changed = self.label != self.p.0;
                if self.label_changed {
                    self.label = self.p.0.clone();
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
        Tagged, TaggedInputs, TaggedOutputs, TaggedSettled, Mismatch, result, Infallible, ok,
        view
    );
}

// ================================================================ pairs: a Vec of groups

mod pairs {
    use super::Mismatch;
    use core::convert::Infallible;
    use graph_std::VecList;

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct PairsInputs {
        pub xs: VecList<(i32, String)>,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct PairsOutputs {
        pub n: i32,
    }

    /// Only the flat `len` is read: the struct keeps it, not the list.
    #[derive(Clone, Debug)]
    pub struct Pairs {
        n: i32,
        next_n: i32,
        n_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct PairsSettled<'a> {
        g: &'a Pairs,
    }

    fn door_xs(xs: &VecList<(i32, String)>) -> bool {
        xs.len() <= 3 && xs.as_slice().iter().all(|g| g.0 >= 1)
    }

    fn n(xs: &VecList<(i32, String)>) -> i32 {
        xs.len() as i32 * 2
    }

    impl Pairs {
        /// `xs` is not in its set.
        pub const XS_NOT_IN_SET: Mismatch = Mismatch::at(2, 10);

        /// # Errors
        ///
        /// [`Self::XS_NOT_IN_SET`] when `xs` is not in its set.
        pub fn new(inputs: PairsInputs) -> Result<Self, Mismatch> {
            if !door_xs(&inputs.xs) {
                return Err(Self::XS_NOT_IN_SET);
            }
            let n = n(&inputs.xs);
            Ok(Self { n, next_n: n, n_changed: false })
        }

        /// # Errors
        ///
        /// [`Self::XS_NOT_IN_SET`] when `xs` is not in its set; the struct keeps the old `xs`.
        pub fn set_xs(&mut self, v: impl Into<VecList<(i32, String)>>) -> Result<(), Mismatch> {
            let v = v.into();
            if !door_xs(&v) {
                return Err(Self::XS_NOT_IN_SET);
            }
            self.next_n = n(&v);
            Ok(())
        }

        pub fn is_stale(&self) -> bool {
            self.next_n != self.n
        }

        pub fn settle(&mut self) -> PairsSettled<'_> {
            self.n_changed = self.next_n != self.n;
            self.n = self.next_n;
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
        pub fn to_outputs(self) -> PairsOutputs {
            PairsOutputs { n: self.g.n }
        }
    }

    graph_runtime::impl_graph!(
        Pairs, PairsInputs, PairsOutputs, PairsSettled, Mismatch, result, Infallible, ok, view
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

    /// `[Int32 & > 0, Int32 & < 0; _]`: a positive member, then a negative one, again.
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
        pub fn to_outputs(self) -> ShapesOutputs {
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

    #[derive(Clone, Debug)]
    pub struct Ends {
        both: i128,
        next_both: i128,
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
            Self { both, next_both: both, both_changed: false }
        }
        pub fn set_xs(&mut self, v: impl Into<VecList<i32>>) {
            self.next_both = both(&v.into());
        }
        pub fn is_stale(&self) -> bool {
            self.next_both != self.both
        }
        pub fn settle(&mut self) -> EndsSettled<'_> {
            self.both_changed = self.next_both != self.both;
            self.both = self.next_both;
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
        pub fn to_outputs(self) -> EndsOutputs {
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
    let mut g = Tagged::new(TaggedInputs { p: ("a".to_string(), 4) }).unwrap();
    let s = g.settle();
    assert_eq!(s.label(), "a");
    assert_eq!(s.after(), 5);
    assert!(g.set_p(("b".to_string(), 0)).is_err());
}

#[test]
fn a_repeating_group_is_a_vec_of_tuples() {
    let xs = graph_std::VecList::from_vec(vec![(1, "a".to_string()), (2, "b".to_string())]);
    let mut g = Pairs::new(PairsInputs { xs }).unwrap();
    assert_eq!(g.settle().n(), 4);
    assert!(g.set_xs(graph_std::VecList::from_vec(vec![(0, "a".to_string())])).is_err());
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
