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
//! `step` is read only through `step.result`, so the setter reduces it (README rule 1):
//! `next_out` is the result of the step given last, `out` what the last settle reported.
//! A different step with the same result (`Inc { x: 3 }`, `Dbl { x: 2 }`) leaves the struct
//! not stale, and there is no `stale` flag: the struct is stale exactly when they differ.
//! The step itself is kept too, as given, for `to_inputs` (a result cannot be read back
//! into the step that made it).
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

pub use run::{Run, RunInputs, RunOutputs, RunSettled};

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
        step: Step,
        next_out: i64,
        out: i64,
        out_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct RunSettled<'a> {
        g: &'a Run,
    }

    impl Run {
        #[must_use]
        pub const fn new(inputs: RunInputs) -> Self {
            let out = inputs.step.result();
            Self { step: inputs.step, next_out: out, out, out_changed: false }
        }

        /// The inputs the next `settle` works from.
        pub const fn to_inputs(&self) -> RunInputs {
            RunInputs { step: self.step }
        }

        /// Changes the inputs at once, as their setters would.
        pub fn update(&mut self, f: impl FnOnce(&mut RunInputs)) {
            let mut next = self.to_inputs();
            f(&mut next);
            self.set_step(next.step);
        }

        /// Sets `step`; the next `settle` reports what it reaches.
        pub const fn set_step(&mut self, v: Step) {
            self.step = v;
            self.next_out = v.result();
        }

        /// Would `settle` do any work?
        pub const fn is_stale(&self) -> bool {
            self.next_out != self.out
        }

        /// Brings every output up to date with the inputs given since the last settle.
        pub const fn settle(&mut self) -> RunSettled<'_> {
            self.out_changed = self.next_out != self.out;
            self.out = self.next_out;
            RunSettled { g: self }
        }

        /// The outputs of the last settle.
        pub const fn settled(&self) -> RunSettled<'_> {
            RunSettled { g: self }
        }
    }

    impl RunSettled<'_> {
        pub const fn out(self) -> i64 {
            self.g.out
        }
        /// Whether `out` changed in the last settle.
        pub const fn out_changed(self) -> bool {
            self.g.out_changed
        }
        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(self) -> RunOutputs {
            RunOutputs { out: self.g.out }
        }
    }

    graph_runtime::impl_graph!(Run, RunInputs, RunOutputs, RunSettled, Infallible, ok, Infallible, ok, view);
}

// ---------------------------------------------------------------- the scenarios

/// `crates/graph/tests/book_rust.rs`, `a_choice_of_structs_is_an_enum`.
#[test]
fn a_choice_of_structs_is_an_enum() {
    let mut g = Run::new(RunInputs { step: Step::Inc(Inc { x: 3 }) });
    assert_eq!(g.settle().out(), 4);
    g.set_step(Step::Dbl(Dbl { x: 3 }));
    assert_eq!(g.settle().out(), 6);
    // the known field is a constant of its alternative
    const KIND: &str = Step::Dbl(Dbl { x: 0 }).kind();
    assert_eq!((Inc::KIND, KIND), ("inc", "dbl"));
}

#[test]
fn the_result_is_exact() {
    let mut g = Run::new(RunInputs { step: Step::Inc(Inc { x: i32::MAX }) });
    assert_eq!(g.settle().out(), i32::MAX as i64 + 1);
    g.set_step(Step::Dbl(Dbl { x: i32::MIN }));
    assert_eq!(g.settle().out(), i32::MIN as i64 * 2);
    // the same step again: nothing to do
    g.set_step(Step::Dbl(Dbl { x: i32::MIN }));
    assert!(!g.is_stale());
    // another step with the same result: nothing to do either
    let mut g = Run::new(RunInputs { step: Step::Inc(Inc { x: 3 }) });
    g.set_step(Step::Dbl(Dbl { x: 2 }));
    assert!(!g.is_stale());
    assert!(!g.settle().out_changed());
}

#[test]
fn run_is_const_capable() {
    const OUT: i64 = {
        let mut g = Run::new(RunInputs { step: Step::Inc(Inc { x: 1 }) });
        g.set_step(Step::Dbl(Dbl { x: 21 }));
        g.settle().out()
    };
    assert_eq!(OUT, 42);
    use graph_runtime::Graph;
    assert_eq!(Run::eval(RunInputs { step: Step::Inc(Inc { x: 9 }) }).unwrap().out, 10);
}

#[test]
fn an_update_keeps_the_step_as_given() {
    let mut g = Run::new(RunInputs { step: Step::Inc(Inc { x: 3 }) });
    g.settle();
    g.update(|i| i.step = Step::Dbl(Dbl { x: 2 }));
    // the same result: nothing to do, and the step is the one given
    assert!(!g.is_stale());
    assert_eq!(g.to_inputs(), RunInputs { step: Step::Dbl(Dbl { x: 2 }) });
    g.update(|i| {
        if let Step::Dbl(d) = &mut i.step {
            d.x += 1;
        }
    });
    assert_eq!(g.settle().out(), 6);
}
