//! Target for book section 6:
//!
//! ```text
//! Inc:  { kind: "inc", x: Int32, result: x + 1 };
//! Dbl:  { kind: "dbl", x: Int32, result: x * 2 };
//! Step: Inc | Dbl;
//! run:  { step: Step, out: step.result };
//! ```
//!
//! A choice of structs is an `enum` of plain structs; `kind` (known per alternative) and
//! `result` (computed) are not stored. `x + 1` and `x * 2` of an `Int32` are exact, so the
//! result is an `i64`: it cannot overflow. All `const`.
//!
//! `step` is read only through `step.result`, so the setter reduces it (README rule 1):
//! `next_out` is the result of the step given last, `out` what the last settle reported.
//! A different step with the same result (`Inc { x: 3 }`, `Dbl { x: 2 }`) leaves the struct
//! not stale, and there is no `stale` flag: the struct is stale exactly when they differ.

use crate::{graph_runtime, graph_std}; // see targets.rs
use graph_runtime::Graph;
use graph_std::Store;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Inc {
    pub x: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Dbl {
    pub x: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Step {
    Inc(Inc),
    Dbl(Dbl),
}

impl Step {
    /// `step.result`: one `match`, each arm the alternative's own `result`.
    const fn result(self) -> i64 {
        match self {
            Step::Inc(Inc { x }) => x as i64 + 1,
            Step::Dbl(Dbl { x }) => x as i64 * 2,
        }
    }
}

// The stores (book section 10), because the program exports `Step`. Every field of these
// structs is a `Copy` number, so, as for the numbers themselves, a value is its own look and
// its own parts: no `…Look`/`…Parts` types to define.
pub type IncLook<'a> = Inc;
pub type DblLook<'a> = Dbl;
pub type StepLook<'a> = Step;

macro_rules! copy_store {
    ($($t:ty),*) => {$(
        impl Store for $t {
            type Look<'a> = $t;
            type Parts = $t;
            fn look(&self) -> $t {
                *self
            }
            fn make(parts: $t) -> $t {
                parts
            }
            fn from_look(look: $t) -> $t {
                look
            }
        }
    )*};
}
copy_store!(Inc, Dbl, Step);

pub struct RunInputs {
    pub step: Step,
}

#[derive(Clone, Debug)]
pub struct RunOutputs {
    pub out: i64,
}

pub struct Run {
    next_out: i64,
    out: i64,
    out_changed: bool,
}

pub struct RunSettled<'a> {
    g: &'a Run,
}

impl Run {
    pub const fn new(inputs: RunInputs) -> Run {
        let out = inputs.step.result();
        Run { next_out: out, out, out_changed: false }
    }

    pub const fn set_step(&mut self, v: Step) {
        self.next_out = v.result();
    }

    pub const fn is_stale(&self) -> bool {
        self.next_out != self.out
    }

    pub const fn settle(&mut self) -> RunSettled<'_> {
        self.out_changed = self.next_out != self.out;
        self.out = self.next_out;
        RunSettled { g: self }
    }

    pub const fn settled(&self) -> Option<RunSettled<'_>> {
        Some(RunSettled { g: self })
    }
}

impl RunSettled<'_> {
    pub const fn out(&self) -> &i64 {
        &self.g.out
    }
    pub const fn out_changed(&self) -> bool {
        self.g.out_changed
    }
    pub const fn to_outputs(&self) -> RunOutputs {
        RunOutputs { out: self.g.out }
    }
}

impl Graph for Run {
    type Inputs = RunInputs;
    type Outputs = RunOutputs;
    type Settled<'a> = RunSettled<'a>;
    type InputError = core::convert::Infallible;
    type Trap = core::convert::Infallible;
    fn try_new(inputs: RunInputs) -> Result<Self, Self::InputError> {
        Ok(Run::new(inputs))
    }
    fn try_settle(&mut self) -> Result<RunSettled<'_>, Self::Trap> {
        Ok(self.settle())
    }
    fn last_settled(&self) -> Option<RunSettled<'_>> {
        self.settled()
    }
    fn needs_settle(&self) -> bool {
        self.is_stale()
    }
    fn outputs(&mut self) -> Result<RunOutputs, Self::Trap> {
        Ok(self.settle().to_outputs())
    }
}

// ---------------------------------------------------------------- the scenarios

/// `crates/graph/tests/book_rust.rs`, `a_choice_of_structs_is_an_enum`.
#[test]
fn a_choice_of_structs_is_an_enum() {
    let mut g = Run::new(RunInputs { step: Step::Inc(Inc { x: 3 }) });
    assert_eq!(*g.settle().out(), 4);
    g.set_step(Step::Dbl(Dbl { x: 3 }));
    assert_eq!(*g.settle().out(), 6);
    // the stores answer the looks of the definition
    assert!(matches!(Step::Inc(Inc { x: 1 }).look(), StepLook::Inc(IncLook { x: 1 })));
}

#[test]
fn the_result_is_exact() {
    let mut g = Run::new(RunInputs { step: Step::Inc(Inc { x: i32::MAX }) });
    assert_eq!(*g.settle().out(), i32::MAX as i64 + 1);
    g.set_step(Step::Dbl(Dbl { x: i32::MIN }));
    assert_eq!(*g.settle().out(), i32::MIN as i64 * 2);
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
        *g.settle().out()
    };
    assert_eq!(OUT, 42);
    assert_eq!(Run::eval(RunInputs { step: Step::Inc(Inc { x: 9 }) }).unwrap().out, 10);
}
