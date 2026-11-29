//! Target for a struct whose walks run at once (`build.parallel: Parallel`; book, "What the
//! compiler makes", `parallel`; DESIGN_OPTIMIZER.md section 6; OPEN_QUESTIONS 116). The
//! program is `PROGRAM` below.
//!
//! The language has no order: the members of a walk whose work does not read each other may be
//! worked out at once. `labels` makes a text for each member, more than a few operations, so
//! with `Parallel` it is rayon's `par_iter` over the members, collected in their order;
//! `doubled` is a few operations a member (a thread costs more than it saves), so it stays one
//! loop, `Parallel` or not. The body of the walk reads nothing of `self`: what it needs is the
//! member, so the closure is `Send` and `Sync` with nothing bound first, and the cells stay
//! `OnceCell`s (no thread reads one).
//!
//! rayon comes through graph-std's feature `parallel`, which the code names
//! (`ParallelFeature`), so a crate without it is told which to switch on.

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

/// graph-std's `parallel` feature must be on: a walk runs at once.
const _: graph_std::ParallelFeature = graph_std::ParallelFeature;

pub use scores::*;

/// The program this is the target of.
pub const PROGRAM: &str = r#"/// Each score, shown; and each doubled.
Scores: {
    points:  [Int32; _],
    labels:  [f"{p} points" for p in points],
    doubled: [p * 2 for p in points],
};
Scores.build.visible: true;
Scores.build.parallel: Parallel;
"#;

mod scores {
    use core::cell::OnceCell;
    use core::convert::Infallible;
    use graph_std::VecList;

    /// Each score, shown; and each doubled.
    #[derive(Clone, Debug)]
    pub struct Scores {
        inputs: ScoresInputs,
        doubled: OnceCell<VecList<i64>>,
        labels: OnceCell<VecList<String>>,
    }

    #[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
    pub struct ScoresInputs {
        pub points: VecList<i32>,
    }

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct ScoresOutputs {
        pub labels: VecList<String>,
        pub doubled: VecList<i64>,
    }

    impl Scores {
        #[must_use]
        pub const fn new(inputs: ScoresInputs) -> Self {
            Self { inputs, doubled: OnceCell::new(), labels: OnceCell::new() }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &ScoresInputs {
            &self.inputs
        }

        /// Changes the inputs at once: new points forget both lists.
        pub fn update(&mut self, f: impl FnOnce(&mut ScoresInputs)) {
            let old = self.inputs.clone();
            f(&mut self.inputs);
            if old.points != self.inputs.points {
                self.doubled.take();
                self.labels.take();
            }
        }

        /// A few operations a member: one loop.
        pub fn doubled(&self) -> &VecList<i64> {
            self.doubled.get_or_init(|| VecList::from_vec(self.inputs.points.iter().map(|p| *p as i64 * 2).collect()))
        }

        /// A text made for each member: the members at once, in their order.
        pub fn labels(&self) -> &VecList<String> {
            self.labels.get_or_init(|| {
                use graph_std::rayon::prelude::*;
                VecList::from_vec(self.inputs.points.as_slice().par_iter().map(|p| format!("{p} points")).collect())
            })
        }

        /// `update(|i| i.points = v)`.
        pub fn set_points(&mut self, v: impl Into<VecList<i32>>) {
            let v = v.into();
            self.update(|i| i.points = v)
        }

        /// The outputs by value (each worked out if it is not yet).
        #[must_use]
        pub fn to_outputs(&self) -> ScoresOutputs {
            ScoresOutputs { labels: self.labels().clone(), doubled: self.doubled().clone() }
        }
    }

    graph_runtime::impl_graph!(Scores, ScoresInputs, ScoresOutputs, Infallible, ok, cells [doubled, labels]);
}

// ---------------------------------------------------------------- the scenarios
// `crates/graph/tests/all/optimizer.rs`, "parallel"

#[cfg(test)]
mod tests {
    use super::*;
    use graph_std::VecList;

    #[test]
    fn the_walk_at_once_gives_the_members_in_their_order() {
        let points: Vec<i32> = (0..5000).map(|n| n * 7 - 1000).collect();
        let mut s = Scores::new(ScoresInputs { points: VecList::from_vec(points.clone()) });
        let labels: Vec<String> = points.iter().map(|p| format!("{p} points")).collect();
        assert_eq!(s.labels().as_slice(), labels.as_slice());
        assert_eq!(s.doubled().as_slice()[3], 2 * (3 * 7 - 1000));
        s.set_points(VecList::from_vec(vec![2, -1]));
        assert_eq!(s.labels().as_slice(), ["2 points", "-1 points"]);
        assert_eq!(s.to_outputs().doubled.as_slice(), [4, -2]);
        // none at all
        s.set_points(VecList::from_vec(vec![]));
        assert!(s.labels().as_slice().is_empty());
    }
}
