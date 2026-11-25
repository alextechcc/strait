//! Target for a listed field that holds a struct (the designer, 2026-11-24, "Exports list
//! their outputs"):
//!
//! ```text
//! Foo: { n: Int32, a: n * 2, junk: n + 100 };
//! Out: { n: Int32, f: Foo: { n }, a: f.a };
//! export Out;
//! ```
//!
//! What Rust reads is exactly the fields `Out` lists that the program works out: `f` and
//! `a`. `f` is one output, a `Foo`: a plain struct of the fields of `Foo` worked out as the
//! program runs, `a` and `junk` (`n` is what Rust gave, and is not given back). It is not
//! flattened into `f_a` and `f_junk`. `junk` is worked out because `f` is listed; a program
//! that wants only `a` lists only `a`.
//!
//! The struct keeps `f` whole, as a `Foo`, and `f()` returns it by reference; each field
//! of it has its own flag, as any output has: `a` *is* `f.a`, so it reads the same field
//! and flag. `f_changed` is whether either changed.

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

pub use out::{Foo, Out, OutInputs, OutOutputs, OutSettled};

mod out {
    use core::convert::Infallible;

    /// The fields of a `Foo` worked out as the program runs.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct Foo {
        pub a: i64,
        pub junk: i64,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
    pub struct OutInputs {
        pub n: i32,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct OutOutputs {
        pub f: Foo,
        pub a: i64,
    }

    #[derive(Clone, Debug)]
    pub struct Out {
        n: i32,
        f: Foo,
        stale: bool,
        f_a_changed: bool,
        f_junk_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct OutSettled<'a> {
        g: &'a Out,
    }

    impl Out {
        #[must_use]
        pub const fn new(inputs: OutInputs) -> Self {
            let n = inputs.n;
            Self {
                n,
                f: Foo { a: n as i64 * 2, junk: n as i64 + 100 },
                stale: false,
                f_a_changed: false,
                f_junk_changed: false,
            }
        }

        /// The inputs the next `settle` works from.
        pub const fn to_inputs(&self) -> OutInputs {
            OutInputs { n: self.n }
        }

        /// Changes the inputs at once, as their setters would.
        pub fn update(&mut self, f: impl FnOnce(&mut OutInputs)) {
            let mut next = self.to_inputs();
            f(&mut next);
            self.set_n(next.n);
        }

        /// Sets `n`; the next `settle` reports what it reaches.
        pub const fn set_n(&mut self, v: i32) {
            if self.n != v {
                self.n = v;
                self.stale = true;
            }
        }

        /// Would `settle` do any work?
        pub const fn is_stale(&self) -> bool {
            self.stale
        }

        /// Brings every output up to date with the inputs given since the last settle.
        pub const fn settle(&mut self) -> OutSettled<'_> {
            self.f_a_changed = false;
            self.f_junk_changed = false;
            if self.stale {
                let f_a = self.n as i64 * 2;
                let f_junk = self.n as i64 + 100;
                self.f_a_changed = self.f.a != f_a;
                self.f.a = f_a;
                self.f_junk_changed = self.f.junk != f_junk;
                self.f.junk = f_junk;
                self.stale = false;
            }
            OutSettled { g: self }
        }

        /// The outputs of the last settle.
        pub const fn settled(&self) -> OutSettled<'_> {
            OutSettled { g: self }
        }
    }

    impl<'a> OutSettled<'a> {
        pub const fn f(self) -> &'a Foo {
            &self.g.f
        }
        /// Whether `f` changed in the last settle.
        pub const fn f_changed(self) -> bool {
            self.g.f_a_changed || self.g.f_junk_changed
        }
        pub const fn a(self) -> i64 {
            self.g.f.a
        }
        /// Whether `a` changed in the last settle.
        pub const fn a_changed(self) -> bool {
            self.g.f_a_changed
        }
        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(self) -> OutOutputs {
            OutOutputs { f: self.g.f, a: self.g.f.a }
        }
    }

    graph_runtime::impl_graph!(Out, OutInputs, OutOutputs, OutSettled, Infallible, ok, Infallible, ok, view);
}

// ---------------------------------------------------------------- the scenarios

#[test]
fn a_listed_struct_is_one_output_of_its_own_type() {
    let mut g = Out::new(OutInputs { n: 5 });
    let s = g.settle();
    assert_eq!(s.f(), &Foo { a: 10, junk: 105 });
    assert_eq!(s.a(), 10);
    g.set_n(6);
    let s = g.settle();
    assert!(s.f_changed() && s.a_changed());
    assert_eq!(s.to_outputs(), OutOutputs { f: Foo { a: 12, junk: 106 }, a: 12 });
    g.set_n(6);
    assert!(!g.is_stale());
}

#[test]
fn an_update_sets_the_input() {
    let mut g = Out::new(OutInputs { n: 5 });
    g.settle();
    g.update(|i| i.n *= 2);
    assert_eq!(g.to_inputs(), OutInputs { n: 10 });
    assert_eq!(g.settle().f(), &Foo { a: 20, junk: 110 });
}
