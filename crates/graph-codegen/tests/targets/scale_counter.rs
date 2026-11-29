//! Target: `scale`, a plain struct Rust runs, and beside it `acc`, a `Machine` that adds up
//! the steps handed to it (book: State, "Machines"; `acc` in `crates/graph/tests/events_rust.rs`).
//! Hand-written first; the generator is to be changed to match.
//!
//! Each output of `scale` is one machine operation on the inputs, cheaper than the test of a
//! cell, so no output has a cell: each getter works its output out from the inputs when read
//! (a `const fn`), and the struct is its inputs alone.
//!
//! `acc` keeps one `Int64`, its total, stepped by each `Add`: `before.total + a.step` is exact,
//! and the `match` gives 0 where it is not an `Int64`, which is Rust's `checked_add` (an `i64`
//! plus an `i32` widened). The step is a `const fn` of the total and the one field of the one
//! kind it steps on. `big` is read only by what `acc` sends, so it is worked out there and not
//! kept. `acc` answers its steps, `Init` among them: `new()` sends the start's total.

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

/// The program this is the target of.
pub const PROGRAM: &str = r#"scale: { a: F64, b: F64, double: a * 2.0, triple: b * 3.0 };
scale.build.visible: true;

Add: { id, step: Int32 };
Total: { id, total: Int64, big: Bool };
display: Entity: { id };
Acc: Machine: Sender: {
    on: [Add],
    { total: Int64 }: match event {
        Init   => { total: 0 },
        a: Add => { total: match before.total + a.step { t: Int64 => t, _ => 0 } },
    },
    big:        total > 5,
    events_out: [Total: { to: display, total, big }],
};
acc: Acc: Receiver: { id };
"#;

pub use scale::{Scale, ScaleInputs, ScaleOutputs};

// ================================================================ scale

mod scale {
    use core::convert::Infallible;

    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct ScaleInputs {
        pub a: f64,
        pub b: f64,
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct ScaleOutputs {
        pub double: f64,
        pub triple: f64,
    }

    /// `scale`: its inputs. Each output is one multiplication, worked out when read.
    #[derive(Clone, Debug)]
    pub struct Scale {
        inputs: ScaleInputs,
    }

    impl Scale {
        #[must_use]
        pub const fn new(inputs: ScaleInputs) -> Self {
            Self { inputs }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &ScaleInputs {
            &self.inputs
        }

        /// Changes the inputs at once (nothing is kept to forget, nothing can be refused).
        pub fn update(&mut self, f: impl FnOnce(&mut ScaleInputs)) {
            f(&mut self.inputs);
        }

        /// `update(|i| i.a = v)`.
        pub fn set_a(&mut self, v: f64) {
            self.update(|i| i.a = v);
        }

        /// `update(|i| i.b = v)`.
        pub fn set_b(&mut self, v: f64) {
            self.update(|i| i.b = v);
        }

        /// `a * 2.0`: one operation, not worth a cell.
        pub const fn double(&self) -> f64 {
            self.inputs.a * 2.0
        }

        /// `b * 3.0`: one operation, not worth a cell.
        pub const fn triple(&self) -> f64 {
            self.inputs.b * 3.0
        }

        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(&self) -> ScaleOutputs {
            ScaleOutputs { double: self.double(), triple: self.triple() }
        }
    }

    graph_runtime::impl_graph!(Scale, ScaleInputs, ScaleOutputs, Infallible, ok);
}

// ================================================================ acc: on events

/// One step of `Acc`, on an `Add` of `step`: 0 past `Int64`.
#[must_use]
pub const fn acc_step(total: i64, step: i32) -> i64 {
    match total.checked_add(step as i64) {
        Some(t) => t,
        None => 0,
    }
}

/// The things an event can be handed to, and the channels.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum To {
    Acc,
    Topic(String),
}

/// An event handed in.
#[derive(Clone, Debug, PartialEq)]
pub enum In {
    Add { to: To, step: i32 },
    Total { to: To, total: i64, big: bool },
}

/// An event the program sends outside, to `display`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {
    Total { total: i64, big: bool },
}

impl Out {
    /// Who sent it.
    #[must_use]
    pub const fn from(&self) -> To {
        To::Acc
    }
}

/// The program running: `acc`'s total.
#[derive(Clone, Debug)]
pub struct App {
    acc: i64,
}

impl App {
    /// Hands in `Start`: `acc` steps on `Init` and sends its total.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        (Self { acc: 0 }, vec![Out::Total { total: 0, big: false }])
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        match event {
            In::Add { to: To::Acc, step } => {
                self.acc = acc_step(self.acc, step);
                vec![Out::Total { total: self.acc, big: self.acc > 5 }]
            }
            _ => Vec::new(),
        }
    }
}

// ---------------------------------------------------------------- the scenarios

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_compiler::book::events::{App as Evaluated, Sent};

    #[test]
    fn scale_runs_and_gives_what_its_inputs_say() {
        let mut g = Scale::new(ScaleInputs { a: 1.0, b: 1.0 });
        assert_eq!(g.double(), 2.0);
        assert_eq!(g.triple(), 3.0);
        g.set_a(4.0);
        assert_eq!((g.double(), g.triple()), (8.0, 3.0));
        g.set_b(5.0);
        g.set_b(1.0);
        assert_eq!(g.to_outputs(), ScaleOutputs { double: 8.0, triple: 3.0 });
    }

    /// Known inputs, worked out when compiling with the same code.
    #[test]
    fn scale_and_a_step_run_in_const() {
        const D: f64 = Scale::new(ScaleInputs { a: 1.5, b: 0.0 }).double();
        const T: i64 = acc_step(acc_step(0, 4), 3);
        assert_eq!((D, T), (3.0, 7));
    }

    fn texts(out: &[Out]) -> Vec<String> {
        out.iter().map(|Out::Total { total, big }| format!("Total: {{ to: display, total: {total}, big: {big} }}")).collect()
    }

    fn evaluated(out: &[Sent]) -> Vec<String> {
        out.iter().map(|s| s.to_string()).collect()
    }

    /// The Rust and the evaluator agree, event by event, past `Int64` included.
    #[test]
    #[ignore = "waits for the new design's lowering: an earlier-design program (Receiver, Sender, Machine), which the evaluator's library no longer has"]
    fn the_app_and_the_evaluator_agree() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert_eq!(texts(&start), evaluated(&first));
        for (rust, text) in [
            (In::Add { to: To::Acc, step: 2 }, "Add: { to: acc, step: 2 }".to_string()),
            (In::Add { to: To::Acc, step: 4 }, "Add: { to: acc, step: 4 }".to_string()),
            (In::Add { to: To::Acc, step: -7 }, "Add: { to: acc, step: -7 }".to_string()),
            (In::Add { to: To::Topic("acc".into()), step: 9 }, "Add: { to: \"acc\", step: 9 }".to_string()),
            (In::Total { to: To::Acc, total: 1, big: false }, "Total: { to: acc, total: 1, big: false }".to_string()),
            (In::Add { to: To::Acc, step: i32::MAX }, format!("Add: {{ to: acc, step: {} }}", i32::MAX)),
        ] {
            let a = texts(&app.handle(rust));
            let b = evaluated(&ev.handle(&text).unwrap_or_else(|e| panic!("{text}: {e}")));
            assert_eq!(a, b, "{text}");
        }
        assert_eq!(acc_step(i64::MAX - 1, 5), 0);
    }
}
