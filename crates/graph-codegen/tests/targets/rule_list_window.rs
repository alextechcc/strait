//! Target for a rule over lists that reads its own members two keys back, read at a list from
//! Rust (book, "Members at a key", "A recurrence in a loop": `running[xs[2..]]` is two keys
//! back; OPEN_QUESTIONS 144). The program is `PROGRAM` below.
//!
//! `filtered` reads its member at `rest` of `[x, ..rest]`, the list one member shorter, and at
//! `xs[2..]`, two shorter: a recurrence over lists with a window of two, its keys counted by
//! their lengths from `[]` (`postlude.folds`: from 0, a window of two). Read at a list Rust
//! gives, it is worked out as a Rust programmer writes such a fold over a slice: the members at
//! the list's tails from `[]` up, each from the two before it, which are the two locals the loop
//! keeps (`back1`, `back2`). No table, no recursion and no list made: neither tail of the key is
//! made, since all that is read at them is the members the loop keeps.

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

pub use summary::*;

/// The program this is the target of.
pub const PROGRAM: &str = r#"/// Readings, newest first, through a second-order filter: each output reads the two before it.
filtered[xs: [F64; _]]: F64: match xs {
    []          => 0f64,
    [x]         => x,
    [x, ..rest] => x + filtered[rest] * 1.5 - filtered[xs[2..]] * 0.7,
};
/// A list's readings filtered.
summary: { xs: [F64; _], out: filtered[xs] };
summary.build.visible: true;
"#;

mod summary {
    use core::convert::Infallible;

    /// A list's readings filtered.
    #[derive(Clone, Debug)]
    pub struct Summary {
        inputs: SummaryInputs,
    }

    #[derive(Clone, Debug, PartialEq, Default)]
    pub struct SummaryInputs {
        pub xs: graph_std::VecList<f64>,
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct SummaryOutputs {
        pub out: f64,
    }

    /// `filtered`'s member at `xs`: worked out for each tail of `xs` from `[]` up, each from
    /// the two before it, which are all that is kept (`back1` the member at the tail one
    /// shorter, `back2` two shorter).
    fn filtered(xs: &[f64]) -> f64 {
        let (mut back1, mut back2) = (0.0, 0.0);
        for k in (0..=xs.len()).rev() {
            let v = match xs[k..] {
                [] => 0.0,
                [x] => x,
                [x, ..] => x + back1 * 1.5 - back2 * 0.7,
            };
            (back1, back2) = (v, back1);
        }
        back1
    }

    impl Summary {
        #[must_use]
        pub const fn new(inputs: SummaryInputs) -> Self {
            Self { inputs }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &SummaryInputs {
            &self.inputs
        }

        /// Changes the inputs at once.
        pub fn update(&mut self, f: impl FnOnce(&mut SummaryInputs)) {
            f(&mut self.inputs);
        }

        /// `update(|i| i.xs = v)`.
        pub fn set_xs(&mut self, v: impl Into<graph_std::VecList<f64>>) {
            let v = v.into();
            self.update(|i| i.xs = v)
        }

        /// `filtered[xs]`.
        pub fn out(&self) -> f64 {
            filtered(self.inputs.xs.as_slice())
        }

        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(&self) -> SummaryOutputs {
            SummaryOutputs { out: self.out() }
        }
    }

    graph_runtime::impl_graph!(Summary, SummaryInputs, SummaryOutputs, Infallible, ok);
}

// ---------------------------------------------------------------- the scenarios

#[cfg(test)]
mod tests {
    use super::*;

    /// The Rust and the evaluator agree, list by list: the empty list and one member (the
    /// members that read no other), two, and a long one (worked out by the fold on both sides).
    #[test]
    fn the_fold_and_the_evaluator_agree() {
        let lists: Vec<Vec<f64>> = vec![vec![], vec![3.0], vec![3.0, 4.0], vec![30.0, 30.0, -1.5, 0.25], (0..2000).map(|k| f64::from(k % 7) - 2.5).collect()];
        for xs in lists {
            let g = Summary::new(SummaryInputs { xs: xs.clone().into() });
            let shown: Vec<String> = xs.iter().map(|x| format!("{x:?}f64")).collect();
            let src = format!("{PROGRAM}given: [{}];\ny: filtered[given];\n", shown.join(", "));
            let evaluated = graph_compiler::Source::text(&src).evaluate().unwrap_or_else(|e| panic!("{e}")).show("y").unwrap();
            let n: f64 = evaluated.trim_end_matches("f64").parse().unwrap_or_else(|_| panic!("{evaluated}"));
            assert_eq!(n.to_bits(), g.out().to_bits(), "{xs:?}: {evaluated}");
            assert_eq!(g.to_outputs(), SummaryOutputs { out: g.out() });
        }
    }
}
