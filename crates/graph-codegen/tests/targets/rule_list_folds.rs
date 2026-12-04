//! Target for a rule over lists that reads its own members only at the rest of its key, read
//! at a list from Rust (book, "Members at a key", "A recurrence in a loop"; OPEN_QUESTIONS
//! 144). The program is `PROGRAM` below.
//!
//! `total` and `smoothed` each read their member at `rest` of `[x, ..rest]`, the list one
//! member shorter: a recurrence over lists, its keys counted by their lengths from `[]`
//! (`postlude.folds`: from 0, a window of one). Read at a list Rust gives, each is worked out
//! as a Rust programmer writes a fold over a slice: the member at `[]` first, then one step for
//! each member of the list from its oldest (the end of the list, which is newest first), each
//! step from the member before it, which is all that is kept. No table, no recursion and no
//! list made: the rest of the key is never made, since the only thing read at it is the member
//! the loop keeps (`back1`).
//!
//! The list is lent as a slice of what the struct keeps (`as_slice()`), as any list a step
//! only walks.
//!
//! A rule whose members are not numbers or Bools (a struct) is a `fn` that recurses as before
//! (`postlude.members`' `by_value`); in a program on events such a rule read at a topic is one
//! kept value of a struct of its own, stepped by each new member (`events_monitor.rs`).

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

pub use summary::*;

/// The program this is the target of.
pub const PROGRAM: &str = r#"/// The sum of a list of numbers, newest first, added from the oldest.
total[xs: [F64; _]]: F64: match xs {
    []          => 0f64,
    [x, ..rest] => total[rest] + x,
};
/// Readings, newest first, smoothed: each moves the value a fifth of the way, from 20.
smoothed[xs: [F64; _]]: F64: match xs {
    []          => 20f64,
    [x, ..rest] => smoothed[rest] * 0.8 + x * 0.2,
};
/// A list's sum and its readings smoothed (named apart from the rules: inside the braces, a
/// field's name is the field).
summary: { xs: [F64; _], sum: total[xs], smooth: smoothed[xs] };
summary.build.visible: true;
"#;

mod summary {
    use core::convert::Infallible;

    /// A list's total and its readings smoothed.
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
        pub sum: f64,
        pub smooth: f64,
    }

    /// `total`'s member at `xs`: worked out for each tail of `xs` from `[]` up, each from the
    /// member at the tail one shorter, which is all that is kept (`back1`).
    fn total(xs: &[f64]) -> f64 {
        let mut back1 = 0.0;
        for &x in xs.iter().rev() {
            back1 = back1 + x;
        }
        back1
    }

    /// `smoothed`'s member at `xs`: worked out for each tail of `xs` from `[]` up, each from
    /// the member at the tail one shorter, which is all that is kept (`back1`).
    fn smoothed(xs: &[f64]) -> f64 {
        let mut back1 = 20.0;
        for &x in xs.iter().rev() {
            back1 = back1 * 0.8 + x * 0.2;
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

        /// `total[xs]`.
        pub fn sum(&self) -> f64 {
            total(self.inputs.xs.as_slice())
        }

        /// `smoothed[xs]`.
        pub fn smooth(&self) -> f64 {
            smoothed(self.inputs.xs.as_slice())
        }

        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(&self) -> SummaryOutputs {
            SummaryOutputs { sum: self.sum(), smooth: self.smooth() }
        }
    }

    graph_runtime::impl_graph!(Summary, SummaryInputs, SummaryOutputs, Infallible, ok);
}

// ---------------------------------------------------------------- the scenarios

#[cfg(test)]
mod tests {
    use super::*;

    /// The Rust and the evaluator agree, list by list: the empty list (the member at `[]`), one
    /// member, and a long one (worked out by the fold, not by recursion on the evaluator's side
    /// either: `rules.rs`, `rule_at_list`).
    #[test]
    fn the_folds_and_the_evaluator_agree() {
        let lists: Vec<Vec<f64>> = vec![vec![], vec![3.0], vec![3.0, 4.0, 5.0], vec![30.0, 30.0, -1.5, 0.25], (0..2000).map(|k| f64::from(k % 7) - 2.5).collect()];
        for xs in lists {
            let g = Summary::new(SummaryInputs { xs: xs.clone().into() });
            let shown: Vec<String> = xs.iter().map(|x| format!("{x:?}f64")).collect();
            let src = format!("{PROGRAM}given: [{}];\ny: [total[given], smoothed[given]];\n", shown.join(", "));
            let evaluated = graph_compiler::Source::text(&src).evaluate().unwrap_or_else(|e| panic!("{e}")).show("y").unwrap();
            let numbers: Vec<f64> = evaluated
                .trim_matches(|c| c == '[' || c == ']')
                .split(", ")
                .map(|n| n.trim_end_matches("f64").parse().unwrap_or_else(|_| panic!("{evaluated}")))
                .collect();
            assert_eq!(numbers.iter().map(|n| n.to_bits()).collect::<Vec<_>>(), vec![g.sum().to_bits(), g.smooth().to_bits()], "{xs:?}: {evaluated}");
            assert_eq!(g.to_outputs(), SummaryOutputs { sum: g.sum(), smooth: g.smooth() });
        }
    }
}
