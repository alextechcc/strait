//! Target for a rule over lists whose members are structs, read at a list from Rust (book,
//! "Members at a key", "A recurrence in a loop": `running`'s members are structs, `before` the
//! member one step back; OPEN_QUESTIONS 144). The program is `PROGRAM` below.
//!
//! `trend`'s member at `[x, ..rest]` reads its member at `rest` (its field `before`), so its
//! members are worked out as a fold over the list's tails, from `[]` up, as in
//! `rule_list_folds.rs`; here what the loop keeps is a struct, `Trend`, the set the rule says
//! its members are in. Its `before` is no field of it: the step reads it as the member the loop
//! keeps (`back1`), so a struct with a field more than its set says needs no Rust type of its
//! own. A field the step reads twice (`smooth`, which `rate` reads too) is worked out once, as a
//! local of the loop.
//!
//! The struct reads two fields of the member at `xs`: the member is worked out once, kept in a
//! cell (`trend`) as any step two outputs read, and forgotten when `xs` changes.

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

pub use summary::*;

/// The program this is the target of.
pub const PROGRAM: &str = r#"/// Readings, newest first, smoothed, and how much the newest moved them.
Trend: { smooth: F64, rate: F64 };
/// Readings, newest first, smoothed from 20 a fifth of the way at each.
trend[xs: [F64; _]]: Trend: match xs {
    []          => { smooth: 20f64, rate: 0f64 },
    [x, ..rest] => {
        before: trend[rest],
        smooth: before.smooth * 0.8 + x * 0.2,
        rate:   smooth - before.smooth,
    },
};
/// A list's readings, smoothed, and how much the newest moved them.
summary: { xs: [F64; _], smooth: trend[xs].smooth, rate: trend[xs].rate };
summary.build.visible: true;
"#;

mod summary {
    use core::cell::OnceCell;
    use core::convert::Infallible;

    /// Readings, newest first, smoothed, and how much the newest moved them.
    #[derive(Clone, Copy, Default, Debug, PartialEq)]
    pub struct Trend {
        pub rate: f64,
        pub smooth: f64,
    }

    /// A list's readings, smoothed, and how much the newest moved them.
    #[derive(Clone, Debug)]
    pub struct Summary {
        inputs: SummaryInputs,
        trend: OnceCell<Trend>,
    }

    #[derive(Clone, Debug, PartialEq, Default)]
    pub struct SummaryInputs {
        pub xs: graph_std::VecList<f64>,
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct SummaryOutputs {
        pub smooth: f64,
        pub rate: f64,
    }

    /// `trend`'s member at `xs`: worked out for each tail of `xs` from `[]` up, each from the
    /// member at the tail one shorter, which is all that is kept (`back1`).
    fn trend(xs: &[f64]) -> Trend {
        let mut back1 = Trend { rate: 0.0, smooth: 20.0 };
        for &x in xs.iter().rev() {
            let smooth = back1.smooth * 0.8 + x * 0.2;
            back1 = Trend { rate: smooth - back1.smooth, smooth };
        }
        back1
    }

    impl Summary {
        #[must_use]
        pub const fn new(inputs: SummaryInputs) -> Self {
            Self { inputs, trend: OnceCell::new() }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &SummaryInputs {
            &self.inputs
        }

        /// Changes the inputs at once; the member, which reads `xs`, is forgotten.
        pub fn update(&mut self, f: impl FnOnce(&mut SummaryInputs)) {
            f(&mut self.inputs);
            self.trend.take();
        }

        /// `update(|i| i.xs = v)`.
        pub fn set_xs(&mut self, v: impl Into<graph_std::VecList<f64>>) {
            let v = v.into();
            self.update(|i| i.xs = v)
        }

        /// `trend[xs]`, worked out on first read.
        fn trend(&self) -> Trend {
            *self.trend.get_or_init(|| trend(self.inputs.xs.as_slice()))
        }

        /// `trend[xs].rate`.
        pub fn rate(&self) -> f64 {
            self.trend().rate
        }

        /// `trend[xs].smooth`.
        pub fn smooth(&self) -> f64 {
            self.trend().smooth
        }

        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(&self) -> SummaryOutputs {
            SummaryOutputs { smooth: self.smooth(), rate: self.rate() }
        }
    }

    graph_runtime::impl_graph!(Summary, SummaryInputs, SummaryOutputs, Infallible, ok, cells[trend]);
}

// ---------------------------------------------------------------- the scenarios

#[cfg(test)]
mod tests {
    use super::*;

    /// The Rust and the evaluator agree, list by list: the empty list (the member at `[]`), one
    /// member, and a long one, read through both fields.
    #[test]
    fn the_fold_and_the_evaluator_agree() {
        let lists: Vec<Vec<f64>> = vec![vec![], vec![3.0], vec![3.0, 4.0, 5.0], vec![30.0, 30.0, -1.5, 0.25], (0..2000).map(|k| f64::from(k % 7) - 2.5).collect()];
        for xs in lists {
            let g = Summary::new(SummaryInputs { xs: xs.clone().into() });
            let shown: Vec<String> = xs.iter().map(|x| format!("{x:?}f64")).collect();
            let src = format!("{PROGRAM}given: [{}];\ny: [trend[given].smooth, trend[given].rate];\n", shown.join(", "));
            let evaluated = graph_compiler::Source::text(&src).evaluate().unwrap_or_else(|e| panic!("{e}")).show("y").unwrap();
            let numbers: Vec<u64> = evaluated
                .trim_matches(|c| c == '[' || c == ']')
                .split(", ")
                .map(|n| n.trim_end_matches("f64").parse::<f64>().unwrap_or_else(|_| panic!("{evaluated}")).to_bits())
                .collect();
            assert_eq!(numbers, vec![g.smooth().to_bits(), g.rate().to_bits()], "{xs:?}: {evaluated}");
            assert_eq!(g.to_outputs(), SummaryOutputs { smooth: g.smooth(), rate: g.rate() });
        }
    }
}
