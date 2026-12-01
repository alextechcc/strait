//! Target for a list given by Rust, last to first (the library's `reversed`; TODO.md, the
//! lint's TodoMVC check, where `received.reversed` puts the todos in the order they came):
//!
//! ```text
//! Back: { xs: [Int32; _], back: xs.reversed, up: [x for x: > 0 in xs.reversed], n: back.len };
//! Back.build.visible: true;
//! ```
//!
//! `reversed` is written in the prelude (position `i` of the reversed list is position
//! `len - 1 - i`). Rust says the same with what Rust has: the list walked from its end,
//! `iter().rev()`.
//!
//! - **A list made reversed is copied once, from the end**: `back` is the members collected
//!   from `xs.iter().rev()`, in a cell (a copy is a walk, so it is kept once made).
//! - **A walk of a list reversed makes no list between**: `up` filters `xs.iter().rev()`
//!   itself, one pass, no reversed copy made first.
//! - **A list reversed is as long as the list**: `n` is `xs.len()`, read where it is.

#![allow(unused_imports)]

use core::convert::Infallible;

pub use back::{Back, BackInputs, BackOutputs};

mod back {
    use super::Infallible;
    use core::cell::OnceCell;
    use graph_std::VecList;

    #[derive(Clone, Debug)]
    pub struct Back {
        inputs: BackInputs,
        back: OnceCell<VecList<i32>>,
        up: OnceCell<VecList<i32>>,
    }
    #[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
    pub struct BackInputs {
        pub xs: VecList<i32>,
    }
    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct BackOutputs {
        pub back: VecList<i32>,
        pub up: VecList<i32>,
        pub n: i64,
    }

    impl Back {
        #[must_use]
        pub const fn new(inputs: BackInputs) -> Self {
            Self { inputs, back: OnceCell::new(), up: OnceCell::new() }
        }
        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &BackInputs {
            &self.inputs
        }
        /// Changes the inputs at once: a new list forgets both lists.
        pub fn update(&mut self, f: impl FnOnce(&mut BackInputs)) {
            let old = self.inputs.clone();
            f(&mut self.inputs);
            if old.xs != self.inputs.xs {
                self.back.take();
                self.up.take();
            }
        }
        /// `xs.reversed`: the members last to first.
        pub fn back(&self) -> &VecList<i32> {
            self.back.get_or_init(|| VecList::from_vec(self.inputs.xs.iter().rev().copied().collect()))
        }
        /// The members above 0, last to first: one walk from the end.
        pub fn up(&self) -> &VecList<i32> {
            self.up.get_or_init(|| VecList::from_vec(self.inputs.xs.iter().rev().filter(|x| **x > 0).copied().collect()))
        }
        /// As long as `xs`.
        pub fn n(&self) -> i64 {
            self.inputs.xs.len() as i64
        }
        /// `update(|i| i.xs = v)`.
        pub fn set_xs(&mut self, v: impl Into<VecList<i32>>) {
            let v = v.into();
            self.update(|i| i.xs = v)
        }
        /// The outputs by value (each worked out if it is not yet).
        #[must_use]
        pub fn to_outputs(&self) -> BackOutputs {
            BackOutputs { back: self.back().clone(), up: self.up().clone(), n: self.n() }
        }
    }

    graph_runtime::impl_graph!(Back, BackInputs, BackOutputs, Infallible, ok, cells [back, up]);
}

// ---------------------------------------------------------------- the scenarios
// `crates/graph/tests/all/reversed_rust.rs`

#[cfg(test)]
mod tests {
    use super::*;
    use graph_std::VecList;

    #[test]
    fn last_to_first() {
        let mut b = Back::new(BackInputs { xs: VecList::from_vec(vec![3, -1, 7, 0]) });
        assert_eq!(b.back().as_slice(), [0, 7, -1, 3]);
        assert_eq!(b.up().as_slice(), [7, 3]);
        assert_eq!(b.n(), 4);
        b.set_xs(VecList::from_vec(vec![]));
        assert!(b.back().as_slice().is_empty());
        assert!(b.up().as_slice().is_empty());
        assert_eq!(b.to_outputs().n, 0);
    }
}
