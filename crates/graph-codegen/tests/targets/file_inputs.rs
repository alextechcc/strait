//! Target for an export that reads names of the file (the designer, 2026-11-24, "Exports
//! list their outputs"; option B, "an export lists every input it needs"):
//!
//! ```text
//! n: Int32;  m: Int32;
//! foo: { a: n * 2, junk: n + 100 };
//! baz: { r: m - 1, other: f"{m}" };
//! Out: { n, m, a: foo.a, b: baz.r };
//! export Out;
//! ```
//!
//! `Out` lists its inputs, `n` and `m` (`{ n }` is `n: ^n`, the `n` of the file): each is
//! one value, the one `foo` and `baz` read. Its outputs are what it lists that the program
//! works out, `a` and `b`. Nothing listed reads `foo.junk` or `baz.other`, so nothing works
//! them out: they cost nothing.
//!
//! Each output is one operation on one input, so the struct works both out again at each
//! settle (one `stale` flag) and compares each with its old value.

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

pub use out::{Out, OutInputs, OutOutputs, OutSettled};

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
        n: i32,
        m: i32,
        a: i64,
        b: i64,
        stale: bool,
        a_changed: bool,
        b_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct OutSettled<'a> {
        g: &'a Out,
    }

    impl Out {
        #[must_use]
        pub const fn new(inputs: OutInputs) -> Self {
            let OutInputs { n, m } = inputs;
            Self {
                n,
                m,
                a: n as i64 * 2,
                b: m as i64 - 1,
                stale: false,
                a_changed: false,
                b_changed: false,
            }
        }

        /// The inputs the next `settle` works from.
        pub const fn to_inputs(&self) -> OutInputs {
            OutInputs { n: self.n, m: self.m }
        }

        /// Changes several inputs at once, each as its setter would.
        pub fn update(&mut self, f: impl FnOnce(&mut OutInputs)) {
            let mut next = self.to_inputs();
            f(&mut next);
            self.set_n(next.n);
            self.set_m(next.m);
        }

        /// Sets `n`; the next `settle` reports what it reaches.
        pub const fn set_n(&mut self, v: i32) {
            if self.n != v {
                self.n = v;
                self.stale = true;
            }
        }

        /// Sets `m`; the next `settle` reports what it reaches.
        pub const fn set_m(&mut self, v: i32) {
            if self.m != v {
                self.m = v;
                self.stale = true;
            }
        }

        /// Would `settle` do any work?
        pub const fn is_stale(&self) -> bool {
            self.stale
        }

        /// Brings every output up to date with the inputs given since the last settle.
        pub const fn settle(&mut self) -> OutSettled<'_> {
            self.a_changed = false;
            self.b_changed = false;
            if self.stale {
                let a = self.n as i64 * 2;
                let b = self.m as i64 - 1;
                self.a_changed = self.a != a;
                self.a = a;
                self.b_changed = self.b != b;
                self.b = b;
                self.stale = false;
            }
            OutSettled { g: self }
        }

        /// The outputs of the last settle.
        pub const fn settled(&self) -> OutSettled<'_> {
            OutSettled { g: self }
        }
    }

    impl OutSettled<'_> {
        pub const fn a(self) -> i64 {
            self.g.a
        }
        /// Whether `a` changed in the last settle.
        pub const fn a_changed(self) -> bool {
            self.g.a_changed
        }
        pub const fn b(self) -> i64 {
            self.g.b
        }
        /// Whether `b` changed in the last settle.
        pub const fn b_changed(self) -> bool {
            self.g.b_changed
        }
        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(self) -> OutOutputs {
            OutOutputs { a: self.g.a, b: self.g.b }
        }
    }

    graph_runtime::impl_graph!(Out, OutInputs, OutOutputs, OutSettled, Infallible, ok, Infallible, ok, view);
}

// ---------------------------------------------------------------- the scenarios

#[test]
fn the_names_of_the_file_it_reads_are_its_inputs() {
    let mut g = Out::new(OutInputs { n: 3, m: 10 });
    let s = g.settle();
    assert_eq!((s.a(), s.b()), (6, 9));
    g.set_m(i32::MIN);
    let s = g.settle();
    assert!(!s.a_changed() && s.b_changed());
    assert_eq!(s.to_outputs(), OutOutputs { a: 6, b: i32::MIN as i64 - 1 });
}

#[test]
fn an_update_gives_both_inputs_at_once() {
    let mut g = Out::new(OutInputs { n: 3, m: 10 });
    g.settle();
    g.update(|i| {
        i.n = 4;
        i.m = 1;
    });
    assert_eq!(g.to_inputs(), OutInputs { n: 4, m: 1 });
    let s = g.settle();
    assert!(s.a_changed() && s.b_changed());
    assert_eq!((s.a(), s.b()), (8, 0));
}
