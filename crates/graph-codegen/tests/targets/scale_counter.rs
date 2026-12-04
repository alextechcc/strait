//! Target: `scale`, a plain struct Rust runs, and beside it `acc`, an `EventHandler` that adds
//! up the steps handed to it (book: State, "Step by step"). Hand-written first; the generator
//! is to be changed to match.
//!
//! Each output of `scale` is one machine operation on the inputs, cheaper than the test of a
//! cell, so no output has a cell: each getter works its output out from the inputs when read
//! (a `const fn`), and the struct is its inputs alone.
//!
//! `acc` keeps one `Int64`, its total, stepped by each `Add`: `state.total + a.step` is exact,
//! and the `match` gives 0 where it is not an `Int64`, which is Rust's `checked_add` (an `i64`
//! plus an `i32` widened). `big` is read only by what `acc` sends, so it is worked out there
//! from the total just kept, and not kept. `acc` sends at every step, `Init` among them:
//! `start` sends the start's total.

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

/// The program this is the target of.
pub const PROGRAM: &str = r#"scale: { a: F64, b: F64, double: a * 2.0, triple: b * 3.0 };
scale.build.visible: true;

Add:     { id, step: Int32 };
Total:   { id, total: Int64, big: Bool };
display: Entity: { id };
Acc: EventHandler: {
    total: match event {
        Init   => 0,
        a: Add => match state.total + a.step { t: Int64 => t, _ => 0 },
    },
    big:  total > 5,
    send: Total: { to: display, total, big },
};
acc: Acc: { id };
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

/// `Add`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Add {
    pub step: i32,
}

/// `Total`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Total {
    pub total: i64,
    pub big: bool,
}

/// An event handed in, by the path of what takes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `acc`.
    Acc(Add),
}

/// What the program sends to its outside things: one method per kind.
pub trait Outputs {
    /// `Total: { to: display, total, big }`, from `acc`.
    fn total(&mut self, e: Total);
}

/// Every event sent outside, as one value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {
    Total(Total),
}

impl<F: FnMut(Out)> Outputs for F {
    fn total(&mut self, e: Total) {
        self(Out::Total(e));
    }
}

/// The program running: `acc`'s total.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct App {
    /// `acc.total`.
    acc_total: i64,
}

impl App {
    /// The program before any event.
    #[must_use]
    pub const fn new() -> Self {
        Self { acc_total: 0 }
    }

    /// Sends what the program sends before any event: `acc`'s total at `Init`.
    pub fn start(&mut self, out: &mut impl Outputs) {
        out.total(Total { total: 0, big: false });
    }

    /// Hands in one event and handles what it causes; what goes outside goes to `out`.
    pub fn handle(&mut self, e: In, out: &mut impl Outputs) {
        let In::Acc(a) = e;
        // the exact sum, 0 past `Int64`
        self.acc_total = match self.acc_total.checked_add(i64::from(a.step)) {
            Some(t) => t,
            None => 0,
        };
        out.total(Total { total: self.acc_total, big: self.acc_total > 5 });
    }
}

// ---------------------------------------------------------------- the scenarios

#[cfg(test)]
mod scenarios {
    use super::*;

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
    fn scale_runs_in_const() {
        const D: f64 = Scale::new(ScaleInputs { a: 1.5, b: 0.0 }).double();
        assert_eq!(D, 3.0);
    }

    /// `acc` sends its total at the start and after each step; past `Int64` it is 0.
    #[test]
    fn acc_adds_up_its_steps() {
        let mut app = App::new();
        let mut sent = Vec::new();
        app.start(&mut |o| sent.push(o));
        assert_eq!(sent, [Out::Total(Total { total: 0, big: false })]);
        for (step, total) in [(2, 2), (4, 6), (-7, -1), (i32::MAX, i64::from(i32::MAX) - 1)] {
            let mut sent = Vec::new();
            app.handle(In::Acc(Add { step }), &mut |o| sent.push(o));
            assert_eq!(sent, [Out::Total(Total { total, big: total > 5 })]);
        }
        app.acc_total = i64::MAX - 1;
        let mut sent = Vec::new();
        app.handle(In::Acc(Add { step: 5 }), &mut |o| sent.push(o));
        assert_eq!(sent, [Out::Total(Total { total: 0, big: false })]);
    }
}
