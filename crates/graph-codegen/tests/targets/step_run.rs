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
//!
//! `Inc`, `Dbl` and `Step` are the program's data: plain types at the top. What belongs to
//! one name of the program is in a private module of that name (`mod step` for the stores,
//! `mod run` for the struct), re-exported (README, "Where the items go").

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

use crate::{graph_runtime, graph_std}; // see targets.rs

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

pub type IncLook<'a> = Inc;
pub type DblLook<'a> = Dbl;
pub type StepLook<'a> = Step;

mod step {
    use super::*;
    use graph_std::Store;

    // The stores (book section 10), because the program exports `Step`. Every field of these
    // structs is a `Copy` number, so, as for the numbers themselves, a value is its own look and
    // its own parts: no `…Look`/`…Parts` types to define.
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
}

pub use run::{Run, RunInputs, RunOutputs, RunSettled};

mod run {
    use super::*;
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
            Self { next_out: out, out, out_changed: false }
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

        pub const fn settled(&self) -> RunSettled<'_> {
            RunSettled { g: self }
        }
    }

    impl RunSettled<'_> {
        pub const fn out(self) -> i64 {
            self.g.out
        }
        pub const fn out_changed(self) -> bool {
            self.g.out_changed
        }
        #[must_use]
        pub const fn to_outputs(self) -> RunOutputs {
            RunOutputs { out: self.g.out }
        }
    }

    graph_runtime::impl_graph!(Run, RunInputs, RunOutputs, RunSettled, Infallible, ok, Infallible, ok, view);
}

// ---------------------------------------------------------------- the scenarios

use graph_std::Store;

/// `crates/graph/tests/book_rust.rs`, `a_choice_of_structs_is_an_enum`.
#[test]
fn a_choice_of_structs_is_an_enum() {
    let mut g = Run::new(RunInputs { step: Step::Inc(Inc { x: 3 }) });
    assert_eq!(g.settle().out(), 4);
    g.set_step(Step::Dbl(Dbl { x: 3 }));
    assert_eq!(g.settle().out(), 6);
    // the stores answer the looks of the definition
    assert!(matches!(Step::Inc(Inc { x: 1 }).look(), StepLook::Inc(IncLook { x: 1 })));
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
