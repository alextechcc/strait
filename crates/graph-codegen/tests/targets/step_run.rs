//! Target for book section 6:
//!
//! ```text
//! Inc:  { kind: "inc", x: Int32, result: x + 1 };
//! Dbl:  { kind: "dbl", x: Int32, result: x * 2 };
//! Step: Inc | Dbl;
//! run:  { step: Step, out: step.result };
//! ```
//!
//! A choice of structs is an `enum` of plain structs; `kind` (known per alternative) is an
//! associated `const`, and `result` (computed) a `const fn`: neither is stored. `x + 1` and `x * 2` of an `Int32` are exact, so the
//! result is an `i64`: it cannot overflow. All `const`.
//!
//! `run` keeps its input, the step as given, and nothing else: `out` is `step.result`, a
//! `match` and one operation, cheaper than the test of a cell, so it is worked out when read
//! (a `const fn`). `update` has nothing to forget.
//!
//! `Inc`, `Dbl` and `Step` are the program's data: plain types at the top. They have no
//! `Store` impl: nothing in the program keeps them in a store (README rule 10). What belongs
//! to `run` is in a private module of that name, re-exported (README, "Where the items go").

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]


#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Inc {
    pub x: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Dbl {
    pub x: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Step {
    Inc(Inc),
    Dbl(Dbl),
}

impl Inc {
    /// `kind`, known: a constant, not a field.
    pub const KIND: &'static str = "inc";
    /// `result: x + 1`, exact.
    pub const fn result(self) -> i64 {
        self.x as i64 + 1
    }
}

impl Dbl {
    pub const KIND: &'static str = "dbl";
    /// `result: x * 2`, exact.
    pub const fn result(self) -> i64 {
        self.x as i64 * 2
    }
}

impl Step {
    /// `step.kind`: the alternative's constant.
    pub const fn kind(self) -> &'static str {
        match self {
            Step::Inc(_) => Inc::KIND,
            Step::Dbl(_) => Dbl::KIND,
        }
    }
    /// `step.result`: each alternative's own `result`.
    pub const fn result(self) -> i64 {
        match self {
            Step::Inc(s) => s.result(),
            Step::Dbl(s) => s.result(),
        }
    }
}

pub use run::{Run, RunInputs, RunOutputs};

mod run {
    use super::Step;
    use core::convert::Infallible;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct RunInputs {
        pub step: Step,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct RunOutputs {
        pub out: i64,
    }

    #[derive(Clone, Debug)]
    pub struct Run {
        inputs: RunInputs,
    }

    impl Run {
        #[must_use]
        pub const fn new(inputs: RunInputs) -> Self {
            Self { inputs }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &RunInputs {
            &self.inputs
        }

        /// Changes the inputs at once (nothing is kept to forget, nothing can be refused).
        pub fn update(&mut self, f: impl FnOnce(&mut RunInputs)) {
            f(&mut self.inputs);
        }

        /// `update(|i| i.step = v)`.
        pub fn set_step(&mut self, v: Step) {
            self.update(|i| i.step = v);
        }

        /// `step.result`: not worth a cell.
        pub const fn out(&self) -> i64 {
            self.inputs.step.result()
        }

        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(&self) -> RunOutputs {
            RunOutputs { out: self.out() }
        }
    }

    graph_runtime::impl_graph!(Run, RunInputs, RunOutputs, Infallible, ok);
}

// ---------------------------------------------------------------- the scenarios

/// `crates/graph/tests/book_rust.rs`, `a_choice_of_structs_is_an_enum`.
#[test]
fn a_choice_of_structs_is_an_enum() {
    let mut g = Run::new(RunInputs { step: Step::Inc(Inc { x: 3 }) });
    assert_eq!(g.out(), 4);
    g.set_step(Step::Dbl(Dbl { x: 3 }));
    assert_eq!(g.out(), 6);
    // the known field is a constant of its alternative
    const KIND: &str = Step::Dbl(Dbl { x: 0 }).kind();
    assert_eq!((Inc::KIND, KIND), ("inc", "dbl"));
}

#[test]
fn the_result_is_exact() {
    let mut g = Run::new(RunInputs { step: Step::Inc(Inc { x: i32::MAX }) });
    assert_eq!(g.out(), i32::MAX as i64 + 1);
    g.set_step(Step::Dbl(Dbl { x: i32::MIN }));
    assert_eq!(g.out(), i32::MIN as i64 * 2);
}

#[test]
fn run_is_const_capable() {
    const OUT: i64 = Run::new(RunInputs { step: Step::Dbl(Dbl { x: 21 }) }).out();
    assert_eq!(OUT, 42);
    use graph_runtime::Graph;
    assert_eq!(Run::eval(RunInputs { step: Step::Inc(Inc { x: 9 }) }).unwrap().out, 10);
}

#[test]
fn an_update_keeps_the_step_as_given() {
    let mut g = Run::new(RunInputs { step: Step::Inc(Inc { x: 3 }) });
    g.update(|i| i.step = Step::Dbl(Dbl { x: 2 }));
    // the same result, and the step is the one given
    assert_eq!(g.out(), 4);
    assert_eq!(*g.inputs(), RunInputs { step: Step::Dbl(Dbl { x: 2 }) });
    g.update(|i| {
        if let Step::Dbl(d) = &mut i.step {
            d.x += 1;
        }
    });
    assert_eq!(g.out(), 6);
}
