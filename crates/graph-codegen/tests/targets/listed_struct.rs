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
//! The struct keeps each field of `f` on its own, with its own flag, as it keeps any output:
//! `a` *is* `f.a`, so it reads the same field and flag, and `f()` puts the two fields
//! together where it is read (a `Copy` struct of two `i64`s). `f_changed` is whether either
//! changed.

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
        f_a: i64,
        f_junk: i64,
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
                f_a: n as i64 * 2,
                f_junk: n as i64 + 100,
                stale: false,
                f_a_changed: false,
                f_junk_changed: false,
            }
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
                self.f_a_changed = self.f_a != f_a;
                self.f_a = f_a;
                self.f_junk_changed = self.f_junk != f_junk;
                self.f_junk = f_junk;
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
        pub const fn f(self) -> Foo {
            Foo { a: self.g.f_a, junk: self.g.f_junk }
        }
        /// Whether `f` changed in the last settle.
        pub const fn f_changed(self) -> bool {
            self.g.f_a_changed || self.g.f_junk_changed
        }
        pub const fn a(self) -> i64 {
            self.g.f_a
        }
        /// Whether `a` changed in the last settle.
        pub const fn a_changed(self) -> bool {
            self.g.f_a_changed
        }
        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(self) -> OutOutputs {
            OutOutputs { f: self.f(), a: self.g.f_a }
        }
    }

    graph_runtime::impl_graph!(Out, OutInputs, OutOutputs, OutSettled, Infallible, ok, Infallible, ok, view);
}

// ---------------------------------------------------------------- the scenarios

#[test]
fn a_listed_struct_is_one_output_of_its_own_type() {
    let mut g = Out::new(OutInputs { n: 5 });
    let s = g.settle();
    assert_eq!(s.f(), Foo { a: 10, junk: 105 });
    assert_eq!(s.a(), 10);
    g.set_n(6);
    let s = g.settle();
    assert!(s.f_changed() && s.a_changed());
    assert_eq!(s.to_outputs(), OutOutputs { f: Foo { a: 12, junk: 106 }, a: 12 });
    g.set_n(6);
    assert!(!g.is_stale());
}
