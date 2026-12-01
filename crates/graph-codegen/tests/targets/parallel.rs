//! Target for a struct whose walks run at once (`build.parallel: Parallel`; book, "What the
//! compiler makes", `parallel`; DESIGN_OPTIMIZER.md section 6; OPEN_QUESTIONS 116). The
//! program is `PROGRAM` below.
//!
//! The language has no order: the members of a walk whose work does not read each other may be
//! worked out at once. `labels` makes a text for each member, more than a few operations, so
//! with `Parallel` it is rayon's `par_iter` over the members, collected in their order;
//! `shouted` tests each name against a pattern, kept in their order (`filter`); `digits`
//! makes and counts a text for each member and sums the counts, in one walk with no list made
//! between (a sum of whole numbers is the same in any order); `doubled` is a few operations a
//! member (a thread costs more than it saves), so it stays one loop, `Parallel` or not. The
//! body of the walk reads nothing of `self`: what it needs is the member, so the closure is
//! `Send` and `Sync` with nothing bound first, and the cells stay `OnceCell`s (no thread reads
//! one).
//!
//! A walk at once gives each thread at least 64 members (`postlude.parallel.at_least`,
//! rayon's `with_min_len`): a list that arrives shorter is walked on the thread that asks,
//! and a list whose set keeps it shorter is never walked at once.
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
    names:   [Str; _],
    labels:  [f"{p} points" for p in points],
    shouted: [n for n: r"[A-Z]+!" in names],
    digits:  [f"{p}".len for p in points].sum,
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
        digits: OnceCell<i64>,
        labels: OnceCell<VecList<String>>,
        shouted: OnceCell<VecList<String>>,
    }

    #[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
    pub struct ScoresInputs {
        pub points: VecList<i32>,
        pub names: VecList<String>,
    }

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct ScoresOutputs {
        pub labels: VecList<String>,
        pub shouted: VecList<String>,
        pub digits: i64,
        pub doubled: VecList<i64>,
    }

    impl Scores {
        #[must_use]
        pub const fn new(inputs: ScoresInputs) -> Self {
            Self { inputs, doubled: OnceCell::new(), digits: OnceCell::new(), labels: OnceCell::new(), shouted: OnceCell::new() }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &ScoresInputs {
            &self.inputs
        }

        /// Changes the inputs at once: new points forget what is made of them, new names
        /// `shouted`.
        pub fn update(&mut self, f: impl FnOnce(&mut ScoresInputs)) {
            let old = self.inputs.clone();
            f(&mut self.inputs);
            if old.points != self.inputs.points {
                self.doubled.take();
                self.digits.take();
                self.labels.take();
            }
            if old.names != self.inputs.names {
                self.shouted.take();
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
                VecList::from_vec(self.inputs.points.as_slice().par_iter().with_min_len(64).map(|p| format!("{p} points")).collect())
            })
        }

        /// The names that shout: each tested at once, kept in their order.
        pub fn shouted(&self) -> &VecList<String> {
            self.shouted.get_or_init(|| {
                use graph_std::rayon::prelude::*;
                VecList::from_vec(
                    self.inputs.names.as_slice().par_iter().with_min_len(64).filter(|n| graph_runtime::text::matches(n, "[A-Z]+!")).cloned().collect(),
                )
            })
        }

        /// The digits of every score (and its sign), counted at once and summed.
        pub fn digits(&self) -> i64 {
            *self.digits.get_or_init(|| {
                use graph_std::rayon::prelude::*;
                self.inputs.points.as_slice().par_iter().with_min_len(64).map(|p| format!("{p}").len() as i64).sum::<i64>()
            })
        }

        /// `update(|i| i.points = v)`.
        pub fn set_points(&mut self, v: impl Into<VecList<i32>>) {
            let v = v.into();
            self.update(|i| i.points = v)
        }

        /// `update(|i| i.names = v)`.
        pub fn set_names(&mut self, v: impl Into<VecList<String>>) {
            let v = v.into();
            self.update(|i| i.names = v)
        }

        /// The outputs by value (each worked out if it is not yet).
        #[must_use]
        pub fn to_outputs(&self) -> ScoresOutputs {
            ScoresOutputs {
                labels: self.labels().clone(),
                shouted: self.shouted().clone(),
                digits: self.digits(),
                doubled: self.doubled().clone(),
            }
        }
    }

    graph_runtime::impl_graph!(Scores, ScoresInputs, ScoresOutputs, Infallible, ok, cells [doubled, digits, labels, shouted]);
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
        let names: Vec<String> = (0..3000).map(|n| if n % 7 == 0 { format!("HEY{n}!") } else { format!("ANN!{n}") }).collect();
        let mut s = Scores::new(ScoresInputs { points: VecList::from_vec(points.clone()), names: VecList::from_vec(names.clone()) });
        let labels: Vec<String> = points.iter().map(|p| format!("{p} points")).collect();
        assert_eq!(s.labels().as_slice(), labels.as_slice());
        assert_eq!(s.shouted().len(), 0); // (a name is shouted when it is capitals then `!`, whole)
        s.set_names(VecList::from_vec(vec!["HEY!".to_string(), "hey!".to_string(), "YO!".to_string()]));
        assert_eq!(s.shouted().as_slice(), ["HEY!", "YO!"]);
        assert_eq!(s.digits(), points.iter().map(|p| p.to_string().len() as i64).sum::<i64>());
        assert_eq!(s.doubled().as_slice()[3], 2 * (3 * 7 - 1000));
        s.set_points(VecList::from_vec(vec![2, -1]));
        assert_eq!(s.labels().as_slice(), ["2 points", "-1 points"]);
        assert_eq!(s.to_outputs().doubled.as_slice(), [4, -2]);
        assert_eq!(s.digits(), 3);
        // none at all
        s.set_points(VecList::from_vec(vec![]));
        assert!(s.labels().as_slice().is_empty());
    }
}
