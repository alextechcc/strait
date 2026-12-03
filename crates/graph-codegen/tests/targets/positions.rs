//! Target for positions of a list given by Rust, and `or` (book, Data structures: "Lists",
//! "Positions from the end, and past the ends"; The library: "Values that may be missing"):
//!
//! ```text
//! Ends: {
//!     ys:    [Int32; _],
//!     i:     Int32,
//!     n:     Int32 | None,
//!     first: ys[0] or 0,
//!     last:  ys[-1] or 0,
//!     back:  ys[-2] or 0,
//!     at:    ys[i] or -1,
//!     or_n:  n or 7,
//!     or_at: n or (ys[i] or -1),
//! };
//! Ends.build.visible: true;
//! ```
//!
//! A position is the member there or `None`, so each read is an `Option` and `or` its
//! `unwrap_or`. A position known when compiling is what a Rust programmer writes for it:
//! `first()`, `last()`, `get(k)`, and from the end `iter().rev().nth(k - 1)`. A position that
//! arrives may count from either end, so it is `graph_std::at`, which says exactly that.
//! `or` works out its right side only where its left is `None` (OPEN_QUESTIONS 151): a right
//! side that is a constant is `unwrap_or`'s, one that costs something is `unwrap_or_else`'s
//! (`or_at`'s right side is `at`, read as its field).

use core::convert::Infallible;

pub use ends::{Ends, EndsInputs, EndsOutputs};

mod ends {
    use super::Infallible;

    #[derive(Clone, Debug)]
    pub struct Ends {
        inputs: EndsInputs,
    }
    #[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
    pub struct EndsInputs {
        pub ys: graph_std::VecList<i32>,
        pub i: i32,
        pub n: Option<i32>,
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct EndsOutputs {
        pub first: i32,
        pub last: i32,
        pub back: i32,
        pub at: i32,
        pub or_n: i32,
        pub or_at: i32,
    }

    impl Ends {
        #[must_use]
        pub const fn new(inputs: EndsInputs) -> Self {
            Self { inputs }
        }
        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &EndsInputs {
            &self.inputs
        }
        /// Changes the inputs at once: `f` changes any of them.
        pub fn update(&mut self, f: impl FnOnce(&mut EndsInputs)) {
            f(&mut self.inputs);
        }
        pub fn first(&self) -> i32 {
            self.inputs.ys.as_slice().first().copied().unwrap_or(0)
        }
        pub fn last(&self) -> i32 {
            self.inputs.ys.as_slice().last().copied().unwrap_or(0)
        }
        pub fn back(&self) -> i32 {
            self.inputs.ys.iter().rev().nth(1).copied().unwrap_or(0)
        }
        pub fn at(&self) -> i32 {
            graph_std::at(self.inputs.ys.as_slice(), self.inputs.i.into()).copied().unwrap_or(-1)
        }
        pub fn or_n(&self) -> i32 {
            self.inputs.n.unwrap_or(7)
        }
        pub fn or_at(&self) -> i32 {
            self.inputs.n.unwrap_or_else(|| self.at())
        }
        /// `update(|i| i.ys = v)`.
        pub fn set_ys(&mut self, v: impl Into<graph_std::VecList<i32>>) {
            let v = v.into();
            self.update(|i| i.ys = v)
        }
        /// `update(|i| i.i = v)`.
        pub fn set_i(&mut self, v: i32) {
            self.update(|i| i.i = v)
        }
        /// `update(|i| i.n = v)`.
        pub fn set_n(&mut self, v: impl Into<Option<i32>>) {
            let v = v.into();
            self.update(|i| i.n = v)
        }
        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(&self) -> EndsOutputs {
            EndsOutputs {
                first: self.first(),
                last: self.last(),
                back: self.back(),
                at: self.at(),
                or_n: self.or_n(),
                or_at: self.or_at(),
            }
        }
    }
    graph_runtime::impl_graph!(Ends, EndsInputs, EndsOutputs, Infallible, ok);
}

// ---------------------------------------------------------------- the scenarios

#[test]
fn positions_count_from_either_end_and_are_none_past_them() {
    let mut g = Ends::new(EndsInputs { ys: vec![5, 6, 7].into(), i: 0, n: None });
    assert_eq!((g.first(), g.last(), g.back()), (5, 7, 6));
    assert_eq!(g.at(), 5);
    assert_eq!(g.or_n(), 7);
    for (i, at) in [(1, 6), (2, 7), (3, -1), (-1, 7), (-3, 5), (-4, -1), (i32::MIN, -1)] {
        g.set_i(i);
        assert_eq!(g.at(), at, "ys[{i}]");
    }
    g.set_ys(vec![9]);
    assert_eq!((g.first(), g.last(), g.back()), (9, 9, 0));
    g.set_ys(Vec::new());
    assert_eq!((g.first(), g.last(), g.back()), (0, 0, 0));
    assert_eq!(g.or_at(), -1);
    g.set_ys(vec![4]);
    g.set_i(0);
    assert_eq!(g.or_at(), 4);
    g.set_n(3);
    assert_eq!(g.or_n(), 3);
    assert_eq!(g.or_at(), 3);
}
