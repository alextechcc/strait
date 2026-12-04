//! Target for fields of a list given by Rust that `List` writes (`lists.graph`): its `rest`,
//! read as an output and summed, a sum of floats, and the least and greatest members of a
//! list known not to be empty (TODO, "Lists given later"):
//!
//! ```text
//! Fields: { xs: [Int32; _], rest: xs.rest, rest_total: xs.rest.sum };
//! Floats: { xs: [F64; _], total: xs.sum };
//! Least:  { xs: NonEmpty: [F64; _], least: xs.min, most: xs.max };
//! ```
//!
//! - **`rest` is lent**: the list after its first member, `&xs[1..]`, its start cut at the
//!   list's end (the `rest` of `[]` is `[]`), nothing copied; its sum walks it where it is.
//! - **A sum of floats adds them as `sum` is written**, `first + rest.sum`: from the last
//!   member. IEEE's `+` does not mind which side is which, so that is Rust's `sum` of the
//!   members from the end, `iter().rev().sum()`; from the front `[1.0, 1e16, -1e16]` would be
//!   `0.0`, written it is `1.0`. The empty list sums to `-0.0`, the members' `zero`
//!   (OPEN_QUESTIONS 130 (a)), as Rust's `sum::<f64>()` starts.
//! - **`min` and `max` as written**: `first` when it is `<=` (`>=`) the least (greatest) of the
//!   rest, else that: the first of the least, from the last member, kept in one local. The
//!   list is refused at the door when it is empty (`NonEmpty`), so there is always one.

#![allow(unused_imports)]

use core::convert::Infallible;

pub use fields::{Fields, FieldsInputs, FieldsOutputs};
pub use floats::{Floats, FloatsInputs, FloatsOutputs};
pub use least::{Least, LeastInputs, LeastOutputs, Xs};

/// The program this is the target of.
pub const PROGRAM: &str = r#"Fields: { xs: [Int32; _], rest: xs.rest, rest_total: xs.rest.sum };
Floats: { xs: [F64; _], total: xs.sum };
Least:  { xs: NonEmpty: [F64; _], least: xs.min, most: xs.max };
Fields.build.visible: true;
Floats.build.visible: true;
Least.build.visible: true;
"#;

mod fields {
    use super::Infallible;

    #[derive(Clone, Debug)]
    pub struct Fields {
        inputs: FieldsInputs,
    }
    #[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
    pub struct FieldsInputs {
        pub xs: graph_std::VecList<i32>,
    }
    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct FieldsOutputs {
        pub rest: graph_std::VecList<i32>,
        pub rest_total: i128,
    }

    impl Fields {
        #[must_use]
        pub const fn new(inputs: FieldsInputs) -> Self {
            Self { inputs }
        }
        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &FieldsInputs {
            &self.inputs
        }
        /// Changes the inputs at once: `f` changes any of them.
        pub fn update(&mut self, f: impl FnOnce(&mut FieldsInputs)) {
            f(&mut self.inputs);
        }
        /// `xs.rest`, lent: the list after its first member (`[]` after none).
        pub fn rest(&self) -> &[i32] {
            let xs = self.inputs.xs.as_slice();
            &xs[1.min(xs.len())..]
        }
        /// `xs.rest.sum`, walked where the rest is.
        pub fn rest_total(&self) -> i128 {
            self.rest().iter().map(|v| i128::from(*v)).sum()
        }
        /// `update(|i| i.xs = v)`.
        pub fn set_xs(&mut self, v: impl Into<graph_std::VecList<i32>>) {
            let v = v.into();
            self.update(|i| i.xs = v)
        }
        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(&self) -> FieldsOutputs {
            FieldsOutputs { rest: self.rest().to_vec().into(), rest_total: self.rest_total() }
        }
    }
    graph_runtime::impl_graph!(Fields, FieldsInputs, FieldsOutputs, Infallible, ok);
}

mod floats {
    use super::Infallible;

    #[derive(Clone, Debug)]
    pub struct Floats {
        inputs: FloatsInputs,
    }
    #[derive(Clone, Debug, PartialEq, Default)]
    pub struct FloatsInputs {
        pub xs: graph_std::VecList<f64>,
    }
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct FloatsOutputs {
        pub total: f64,
    }

    impl Floats {
        #[must_use]
        pub const fn new(inputs: FloatsInputs) -> Self {
            Self { inputs }
        }
        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &FloatsInputs {
            &self.inputs
        }
        /// Changes the inputs at once: `f` changes any of them.
        pub fn update(&mut self, f: impl FnOnce(&mut FloatsInputs)) {
            f(&mut self.inputs);
        }
        /// `xs.sum`: from the last member, as `first + rest.sum` adds them.
        pub fn total(&self) -> f64 {
            self.inputs.xs.iter().rev().sum()
        }
        /// `update(|i| i.xs = v)`.
        pub fn set_xs(&mut self, v: impl Into<graph_std::VecList<f64>>) {
            let v = v.into();
            self.update(|i| i.xs = v)
        }
        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(&self) -> FloatsOutputs {
            FloatsOutputs { total: self.total() }
        }
    }
    graph_runtime::impl_graph!(Floats, FloatsInputs, FloatsOutputs, Infallible, ok);
}

mod least {
    use graph_runtime::Refusal;

    /// `xs`: a list of floats with at least one member; `new` tests it.
    #[derive(Clone, Debug, PartialEq)]
    pub struct Xs(graph_std::VecList<f64>);
    impl Xs {
        /// A value is refused when it is not in `xs`.
        pub const REFUSAL: Refusal = Refusal::new("xs", "", "not in `xs`", 3, 9);
        /// # Errors
        ///
        /// [`Self::REFUSAL`] when `v` is empty.
        pub fn new(v: graph_std::VecList<f64>) -> Result<Self, Refusal> {
            if v.is_empty() { Err(Self::REFUSAL) } else { Ok(Self(v)) }
        }
        /// The value.
        pub const fn get(&self) -> &graph_std::VecList<f64> {
            &self.0
        }
    }

    #[derive(Clone, Debug)]
    pub struct Least {
        inputs: LeastInputs,
    }
    #[derive(Clone, Debug, PartialEq)]
    pub struct LeastInputs {
        pub xs: Xs,
    }
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct LeastOutputs {
        pub least: f64,
        pub most: f64,
    }

    impl Least {
        #[must_use]
        pub const fn new(inputs: LeastInputs) -> Self {
            Self { inputs }
        }
        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &LeastInputs {
            &self.inputs
        }
        /// Changes the inputs at once: `f` changes any of them.
        pub fn update(&mut self, f: impl FnOnce(&mut LeastInputs)) {
            f(&mut self.inputs);
        }
        /// `xs.min`: the first of the least members.
        pub fn least(&self) -> f64 {
            let xs = self.inputs.xs.0.iter().rev().copied();
            xs.reduce(|kept, x| if x <= kept { x } else { kept }).expect("a list known not to be empty")
        }
        /// `xs.max`: the first of the greatest members.
        pub fn most(&self) -> f64 {
            let xs = self.inputs.xs.0.iter().rev().copied();
            xs.reduce(|kept, x| if x >= kept { x } else { kept }).expect("a list known not to be empty")
        }
        /// `update(|i| i.xs = v)`.
        pub fn set_xs(&mut self, v: Xs) {
            self.update(|i| i.xs = v)
        }
        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(&self) -> LeastOutputs {
            LeastOutputs { least: self.least(), most: self.most() }
        }
    }
    graph_runtime::impl_graph!(Least, LeastInputs, LeastOutputs, core::convert::Infallible, ok);
}

// ---------------------------------------------------------------- the scenarios

#[test]
fn rest_is_the_list_after_its_first_member() {
    let mut g = Fields::new(FieldsInputs::default());
    for (xs, rest, total) in [
        (vec![], vec![], 0),
        (vec![5], vec![], 0),
        (vec![5, 6, 7], vec![6, 7], 13),
        (vec![i32::MIN, i32::MAX, i32::MAX], vec![i32::MAX, i32::MAX], 2 * i128::from(i32::MAX)),
    ] {
        g.set_xs(xs.clone());
        assert_eq!(g.rest(), rest.as_slice(), "{xs:?}");
        assert_eq!(g.rest_total(), total, "{xs:?}");
    }
    assert_eq!(g.to_outputs().rest.as_slice(), [i32::MAX, i32::MAX]);
}

#[test]
fn floats_are_summed_from_the_last() {
    let mut g = Floats::new(FloatsInputs::default());
    assert!(g.total() == 0.0 && g.total().is_sign_negative(), "the empty list sums to -0.0");
    g.set_xs(vec![1.0, 1e16, -1e16]);
    assert_eq!(g.total(), 1.0, "1 + (1e16 + -1e16)");
    g.set_xs(vec![-0.0]);
    assert!(g.total().is_sign_negative());
}

#[test]
fn the_first_of_the_least_and_of_the_greatest() {
    let g = |xs: Vec<f64>| Least::new(LeastInputs { xs: Xs::new(xs.into()).unwrap() });
    assert!(Xs::new(vec![].into()).is_err());
    assert_eq!(g(vec![4.0, 9.0, 1.0]).least(), 1.0);
    assert_eq!(g(vec![4.0, 9.0, 1.0]).most(), 9.0);
    // `0.0` and `-0.0` are `==`: the first of them is kept
    assert!(g(vec![0.0, -0.0]).least().is_sign_positive());
    assert!(g(vec![-0.0, 0.0]).most().is_sign_negative());
}
