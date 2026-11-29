//! Target for an export that reads names of the file (the designer, 2026-11-24, "Exports
//! list their outputs"; option B, "an export lists every input it needs"):
//!
//! ```text
//! n: Int32;  m: Int32;
//! foo: { a: n * 2, junk: n + 100 };
//! baz: { r: m - 1, other: f"{m}" };
//! Out: { n, m, a: foo.a, b: baz.r };
//! Out.build.visible: true;
//! ```
//!
//! `Out` lists its inputs, `n` and `m` (`{ n }` is `n: ^n`, the `n` of the file): each is
//! one value, the one `foo` and `baz` read. Its outputs are what it lists that the program
//! works out, `a` and `b`. Nothing listed reads `foo.junk` or `baz.other`, so nothing works
//! them out: they cost nothing.
//!
//! Each output is one operation on one input, cheaper than the test of a cell, so the
//! struct is its inputs alone and each getter works its output out when read.

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

pub use out::{Out, OutInputs, OutOutputs};

mod out {
    use core::convert::Infallible;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
    pub struct OutInputs {
        pub n: i32,
        pub m: i32,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct OutOutputs {
        pub a: i64,
        pub b: i64,
    }

    #[derive(Clone, Debug)]
    pub struct Out {
        inputs: OutInputs,
    }

    impl Out {
        #[must_use]
        pub const fn new(inputs: OutInputs) -> Self {
            Self { inputs }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &OutInputs {
            &self.inputs
        }

        /// Changes the inputs at once (nothing is kept to forget, nothing can be refused).
        pub fn update(&mut self, f: impl FnOnce(&mut OutInputs)) {
            f(&mut self.inputs);
        }

        /// `update(|i| i.n = v)`.
        pub fn set_n(&mut self, v: i32) {
            self.update(|i| i.n = v);
        }

        /// `update(|i| i.m = v)`.
        pub fn set_m(&mut self, v: i32) {
            self.update(|i| i.m = v);
        }

        /// `foo.a`, `n * 2`: not worth a cell.
        pub const fn a(&self) -> i64 {
            self.inputs.n as i64 * 2
        }

        /// `baz.r`, `m - 1`: not worth a cell.
        pub const fn b(&self) -> i64 {
            self.inputs.m as i64 - 1
        }

        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(&self) -> OutOutputs {
            OutOutputs { a: self.a(), b: self.b() }
        }
    }

    graph_runtime::impl_graph!(Out, OutInputs, OutOutputs, Infallible, ok);
}

// ---------------------------------------------------------------- the scenarios

#[test]
fn the_names_of_the_file_it_reads_are_its_inputs() {
    let mut g = Out::new(OutInputs { n: 3, m: 10 });
    assert_eq!((g.a(), g.b()), (6, 9));
    g.set_m(i32::MIN);
    assert_eq!(g.to_outputs(), OutOutputs { a: 6, b: i32::MIN as i64 - 1 });
}

#[test]
fn an_update_gives_both_inputs_at_once() {
    let mut g = Out::new(OutInputs { n: 3, m: 10 });
    g.update(|i| {
        i.n = 4;
        i.m = 1;
    });
    assert_eq!(*g.inputs(), OutInputs { n: 4, m: 1 });
    assert_eq!((g.a(), g.b()), (8, 0));
}
