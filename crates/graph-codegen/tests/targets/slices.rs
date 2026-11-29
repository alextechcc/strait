//! Target for parts of a list given by Rust at positions chosen while running, and a whole
//! quotient (book, For: "Walking a set of lists"; IMPLEMENTATION_LOG, branch `eval-lists`):
//!
//! ```text
//! Part:   { xs: [Int32; _], a: UInt8, b: UInt8, p: xs[a..b] };
//! Groups: { xs: [Int32; _], whole: (xs.len - xs.len % 3) / 3 };
//! Part.build.visible: true;
//! Groups.build.visible: true;
//! ```
//!
//! - **A part of a list as it is given is lent**: `p` is `&xs[a..b]`, nothing copied and no
//!   cell (it is worked out at each read in two `min`s); `to_outputs` copies it. A part has as
//!   many members as the list has (book): each end is cut at the list's end, `a.min(len)`, and
//!   the end at the start, `a.max(b)`, as Rust writes the smaller and the larger of two.
//! - **A quotient the evaluator knows is whole is integer division**: `len - len % 3` is a whole
//!   number of threes (`Cx::multiple_of`), so `/ 3` is Rust's `/`, exact, and by a number
//!   above 0 it cannot overflow.

#![allow(unused_imports)]

use core::convert::Infallible;

pub use groups::{Groups, GroupsInputs, GroupsOutputs};
pub use part::{Part, PartInputs, PartOutputs};

mod part {
    use super::Infallible;

    #[derive(Clone, Debug)]
    pub struct Part {
        inputs: PartInputs,
    }
    #[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
    pub struct PartInputs {
        pub xs: graph_std::VecList<i32>,
        pub a: u8,
        pub b: u8,
    }
    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct PartOutputs {
        pub p: graph_std::VecList<i32>,
    }

    impl Part {
        #[must_use]
        pub const fn new(inputs: PartInputs) -> Self {
            Self { inputs }
        }
        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &PartInputs {
            &self.inputs
        }
        /// Changes the inputs at once: `f` changes any of them.
        pub fn update(&mut self, f: impl FnOnce(&mut PartInputs)) {
            f(&mut self.inputs);
        }
        /// `xs[a..b]`, lent: each end cut at the list's end, the end at the start.
        pub fn p(&self) -> &[i32] {
            let xs = self.inputs.xs.as_slice();
            let a = usize::from(self.inputs.a).min(xs.len());
            let b = usize::from(self.inputs.b).min(xs.len());
            &xs[a..a.max(b)]
        }
        /// `update(|i| i.xs = v)`.
        pub fn set_xs(&mut self, v: impl Into<graph_std::VecList<i32>>) {
            let v = v.into();
            self.update(|i| i.xs = v)
        }
        /// `update(|i| i.a = v)`.
        pub fn set_a(&mut self, v: u8) {
            self.update(|i| i.a = v)
        }
        /// `update(|i| i.b = v)`.
        pub fn set_b(&mut self, v: u8) {
            self.update(|i| i.b = v)
        }
        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(&self) -> PartOutputs {
            PartOutputs { p: self.p().to_vec().into() }
        }
    }
    graph_runtime::impl_graph!(Part, PartInputs, PartOutputs, Infallible, ok);
}

mod groups {
    use super::Infallible;

    #[derive(Clone, Debug)]
    pub struct Groups {
        inputs: GroupsInputs,
    }
    #[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
    pub struct GroupsInputs {
        pub xs: graph_std::VecList<i32>,
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct GroupsOutputs {
        pub whole: i64,
    }

    impl Groups {
        #[must_use]
        pub const fn new(inputs: GroupsInputs) -> Self {
            Self { inputs }
        }
        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &GroupsInputs {
            &self.inputs
        }
        /// Changes the inputs at once: `f` changes any of them.
        pub fn update(&mut self, f: impl FnOnce(&mut GroupsInputs)) {
            f(&mut self.inputs);
        }
        /// How many whole threes the list holds.
        pub fn whole(&self) -> i64 {
            let len = self.inputs.xs.len() as i64;
            (len - len % 3) / 3
        }
        /// `update(|i| i.xs = v)`.
        pub fn set_xs(&mut self, v: impl Into<graph_std::VecList<i32>>) {
            let v = v.into();
            self.update(|i| i.xs = v)
        }
        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(&self) -> GroupsOutputs {
            GroupsOutputs { whole: self.whole() }
        }
    }
    graph_runtime::impl_graph!(Groups, GroupsInputs, GroupsOutputs, Infallible, ok);
}

// ---------------------------------------------------------------- the scenarios

#[test]
fn a_part_has_as_many_members_as_the_list_has() {
    let mut g = Part::new(PartInputs { xs: vec![5, 6, 7, 8].into(), a: 1, b: 3 });
    assert_eq!(g.p(), [6, 7]);
    for (a, b, p) in [(0, 4, &[5, 6, 7, 8][..]), (3, 9, &[8]), (3, 1, &[]), (9, 12, &[]), (0, 0, &[])] {
        g.update(|i| {
            i.a = a;
            i.b = b;
        });
        assert_eq!(g.p(), p, "xs[{a}..{b}]");
    }
    g.set_a(2);
    g.set_b(4);
    assert_eq!(g.to_outputs().p.as_slice(), [7, 8]);
}

#[test]
fn a_whole_number_of_threes_divided_by_three() {
    let mut g = Groups::new(GroupsInputs::default());
    for (n, whole) in [(0, 0), (2, 0), (3, 1), (5, 1), (9, 3)] {
        g.set_xs(vec![0; n]);
        assert_eq!(g.whole(), whole, "{n}");
    }
}
