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
//! Neither struct has a condition left.
//!
//! Each struct keeps its inputs once, as given. An output that is one cheap operation on them
//! (`tagged`'s `label` and `after`, `pairs`' `n`, `ends`' `both`: a field, a length, the two
//! ends) is worked out where it is read, with no cell, so those structs keep nothing else and
//! `update` has nothing to forget. `shapes` walks its list for each output, so each is a cell
//! (a `OnceCell`, which makes `Shapes` `Send` but not `Sync`; a `Sync` one would have a
//! `std::sync::OnceLock` per step).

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

pub use ends::{Ends, EndsInputs, EndsOutputs};
pub use pairs::{Pairs, PairsInputs, PairsOutputs};
pub use shapes::{Shapes, ShapesInputs, ShapesOutputs};
pub use tagged::{Tagged, TaggedInputs, TaggedOutputs};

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

    /// Both outputs are read straight from `p`: nothing is kept but the inputs.
    #[derive(Clone, Debug)]
    pub struct Tagged {
        inputs: TaggedInputs,
    }

    impl Tagged {
        /// Nothing to test: `p` is of its set's type.
        #[must_use]
        pub const fn new(inputs: TaggedInputs) -> Self {
            Self { inputs }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &TaggedInputs {
            &self.inputs
        }

        /// Changes the inputs at once: nothing is kept that reads them.
        pub fn update(&mut self, f: impl FnOnce(&mut TaggedInputs)) {
            f(&mut self.inputs);
        }

        /// `update(|i| i.p = v)`.
        pub fn set_p(&mut self, v: P) {
            self.update(|i| i.p = v);
        }

        /// `p[1] + 1`, exact.
        pub const fn after(&self) -> i64 {
            self.inputs.p.get().1 as i64 + 1
        }
        /// `p[0]`.
        pub const fn label(&self) -> &str {
            self.inputs.p.get().0.as_str()
        }

        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(&self) -> TaggedOutputs {
            TaggedOutputs { after: self.after(), label: self.label().to_owned() }
        }
    }

    graph_runtime::impl_graph!(Tagged, TaggedInputs, TaggedOutputs, Infallible, ok);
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

    /// Only the flat `len` is read, a length: nothing is kept but the inputs.
    #[derive(Clone, Debug)]
    pub struct Pairs {
        inputs: PairsInputs,
    }

    impl Pairs {
        /// Nothing to test: `xs` is of its set's type.
        #[must_use]
        pub const fn new(inputs: PairsInputs) -> Self {
            Self { inputs }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &PairsInputs {
            &self.inputs
        }

        /// Changes the inputs at once: nothing is kept that reads them.
        pub fn update(&mut self, f: impl FnOnce(&mut PairsInputs)) {
            f(&mut self.inputs);
        }

        /// `update(|i| i.xs = v)`.
        pub fn set_xs(&mut self, v: Xs) {
            self.update(|i| i.xs = v);
        }

        /// The groups times two: at most three groups, so it fits.
        pub fn n(&self) -> i32 {
            self.inputs.xs.get().len() as i32 * 2
        }

        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(&self) -> PairsOutputs {
            PairsOutputs { n: self.n() }
        }
    }

    graph_runtime::impl_graph!(Pairs, PairsInputs, PairsOutputs, Infallible, ok);
}

// ================================================================ shapes: automata as it runs

mod shapes {
    use core::cell::OnceCell;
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

    /// Each output is a walk over the list: a cell each.
    #[derive(Clone, Debug)]
    pub struct Shapes {
        inputs: ShapesInputs,
        alternating: OnceCell<bool>,
        has_zero: OnceCell<bool>,
    }

    impl Shapes {
        /// Nothing to test; works nothing out.
        #[must_use]
        pub const fn new(inputs: ShapesInputs) -> Self {
            Self { inputs, alternating: OnceCell::new(), has_zero: OnceCell::new() }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &ShapesInputs {
            &self.inputs
        }

        /// Changes the inputs at once; another list forgets both outputs.
        pub fn update(&mut self, f: impl FnOnce(&mut ShapesInputs)) {
            let old = self.inputs.clone();
            f(&mut self.inputs);
            if old.xs != self.inputs.xs {
                self.alternating.take();
                self.has_zero.take();
            }
        }

        /// `update(|i| i.xs = v)`.
        pub fn set_xs(&mut self, v: impl Into<VecList<i32>>) {
            self.update(|i| i.xs = v.into());
        }

        /// `xs is [Int32: > 0, Int32: < 0; _]`: a positive member, then a negative one, again.
        pub fn alternating(&self) -> bool {
            *self.alternating.get_or_init(|| {
                let mut want_positive = true;
                for &x in self.inputs.xs.as_slice() {
                    if !(if want_positive { x > 0 } else { x < 0 }) {
                        return false;
                    }
                    want_positive = !want_positive;
                }
                want_positive
            })
        }

        /// `xs is [.._, 0, .._]`: some member is 0.
        pub fn has_zero(&self) -> bool {
            *self.has_zero.get_or_init(|| self.inputs.xs.as_slice().contains(&0))
        }

        /// The outputs by value (each worked out if it is not yet).
        #[must_use]
        pub fn to_outputs(&self) -> ShapesOutputs {
            ShapesOutputs { alternating: self.alternating(), has_zero: self.has_zero() }
        }
    }

    graph_runtime::impl_graph!(Shapes, ShapesInputs, ShapesOutputs, Infallible, ok, cells [alternating, has_zero]);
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

    /// `both` reads the list's ends and its length: nothing is kept but the inputs.
    #[derive(Clone, Debug)]
    pub struct Ends {
        inputs: EndsInputs,
    }

    impl Ends {
        /// Nothing to test.
        #[must_use]
        pub const fn new(inputs: EndsInputs) -> Self {
            Self { inputs }
        }
        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &EndsInputs {
            &self.inputs
        }
        /// Changes the inputs at once: nothing is kept that reads them.
        pub fn update(&mut self, f: impl FnOnce(&mut EndsInputs)) {
            f(&mut self.inputs);
        }
        /// `update(|i| i.xs = v)`.
        pub fn set_xs(&mut self, v: impl Into<VecList<i32>>) {
            self.update(|i| i.xs = v.into());
        }
        pub fn both(&self) -> i128 {
            match self.inputs.xs.as_slice() {
                [a, m @ .., b] => *a as i128 + *b as i128 + m.len() as i128,
                _ => 0,
            }
        }
        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(&self) -> EndsOutputs {
            EndsOutputs { both: self.both() }
        }
    }

    graph_runtime::impl_graph!(Ends, EndsInputs, EndsOutputs, Infallible, ok);
}

// ================================================================ the scenarios

#[test]
fn a_list_from_rust_is_taken_apart_from_both_ends() {
    let mut g = Ends::new(EndsInputs { xs: graph_std::VecList::from_vec(vec![10, 1, 1, 20]) });
    assert_eq!(g.both(), 32);
    g.set_xs(graph_std::VecList::from_vec(vec![5]));
    assert_eq!(g.both(), 0);
}

#[test]
fn a_list_of_fixed_positions_is_a_tuple() {
    let mut g = Tagged::new(TaggedInputs { p: P::new(("a".to_string(), 4)).unwrap() });
    assert_eq!(g.label(), "a");
    assert_eq!(g.after(), 5);
    assert_eq!(P::new(("b".to_string(), 0)), Err(P::REFUSAL));
    g.update(|i| i.p = P::new(("b".to_string(), 1)).unwrap());
    assert_eq!((g.label(), g.after()), ("b", 2));
}

#[test]
fn a_repeating_group_is_a_vec_of_tuples() {
    let xs = graph_std::VecList::from_vec(vec![(1, "a".to_string()), (2, "b".to_string())]);
    let mut g = Pairs::new(PairsInputs { xs: Xs::new(xs).unwrap() });
    assert_eq!(g.n(), 4);
    assert!(Xs::new(graph_std::VecList::from_vec(vec![(0, "a".to_string())])).is_err());
    let four = (1..=4).map(|i| (i, i.to_string())).collect::<Vec<_>>();
    assert_eq!(Xs::new(graph_std::VecList::from_vec(four)), Err(Xs::REFUSAL));
    // another list of the same length: the same `n`, and the list is kept as given
    let other = Xs::new(graph_std::VecList::from_vec(vec![(7, "x".to_string()), (8, "y".to_string())])).unwrap();
    g.update(|i| i.xs = other.clone());
    assert_eq!(g.n(), 4);
    assert_eq!(g.inputs().xs, other);
}

#[test]
fn a_set_made_of_parts_is_tested_in_one_pass() {
    let mut g = Shapes::new(ShapesInputs { xs: graph_std::VecList::from_vec(vec![1, -1, 2, -5]) });
    assert!(g.alternating() && !g.has_zero());
    g.set_xs(graph_std::VecList::from_vec(vec![1, -1, 0]));
    assert!(!g.alternating() && g.has_zero());
}

#[test]
fn an_update_gives_the_list_anew() {
    let mut g = Shapes::new(ShapesInputs::default());
    g.update(|i| i.xs = graph_std::VecList::from_vec(vec![0]));
    assert!(g.has_zero());
    let mut e = Ends::new(EndsInputs::default());
    e.update(|i| i.xs = graph_std::VecList::from_vec(vec![1, 9]));
    assert_eq!(e.inputs().xs.as_slice(), [1, 9]);
    assert_eq!(e.both(), 10);
}
