//! Target for a listed field that holds a struct (the designer, 2026-11-24, "Exports list
//! their outputs"):
//!
//! ```text
//! Foo: { n: Int32, a: n * 2, junk: n + 100 };
//! Out: { n: Int32, f: Foo: { n }, a: f.a };
//! Out.build.visible: true;
//! ```
//!
//! What Rust reads is exactly the fields `Out` lists that the program works out: `f` and
//! `a`. `f` is one output, a `Foo`: a plain struct of the fields of `Foo` worked out as the
//! program runs, `a` and `junk` (`n` is what Rust gave, and is not given back). It is not
//! flattened into `f_a` and `f_junk`. `junk` is worked out because `f` is listed; a program
//! that wants only `a` lists only `a`.
//!
//! The struct keeps `f` whole, as a `Foo` in a cell, and `f()` lends it. `a` is `f.a`, that
//! is `n * 2`: one operation on the input, worked out when read without making `f`.
//! An `Out` is `!Sync` (its cell is a `OnceCell`); a `Sync` variant would hold a
//! `std::sync::OnceLock`, with the same code.

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

pub use out::{Foo, Out, OutInputs, OutOutputs};

mod out {
    use core::cell::OnceCell;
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
        inputs: OutInputs,
        f: OnceCell<Foo>,
    }

    impl Out {
        /// Nothing to test, and nothing is worked out until it is read.
        #[must_use]
        pub const fn new(inputs: OutInputs) -> Self {
            Self { inputs, f: OnceCell::new() }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &OutInputs {
            &self.inputs
        }

        /// Changes the inputs at once (nothing here can be refused). What reads an input
        /// that changed is forgotten, to be worked out again when read.
        pub fn update(&mut self, f: impl FnOnce(&mut OutInputs)) {
            let old = self.inputs;
            f(&mut self.inputs);
            if old.n != self.inputs.n {
                self.f.take();
            }
        }

        /// `update(|i| i.n = v)`.
        pub fn set_n(&mut self, v: i32) {
            self.update(|i| i.n = v);
        }

        /// `Foo: { n }`, kept whole.
        pub fn f(&self) -> &Foo {
            self.f.get_or_init(|| {
                let n = i64::from(self.inputs.n);
                Foo { a: n * 2, junk: n + 100 }
            })
        }

        /// `f.a`, `n * 2`: not worth a cell, and `f` is not made for it.
        pub const fn a(&self) -> i64 {
            self.inputs.n as i64 * 2
        }

        /// The outputs by value (each worked out if it is not yet).
        #[must_use]
        pub fn to_outputs(&self) -> OutOutputs {
            OutOutputs { f: *self.f(), a: self.a() }
        }
    }

    graph_runtime::impl_graph!(Out, OutInputs, OutOutputs, Infallible, ok, cells [f]);
}

// ---------------------------------------------------------------- the scenarios

#[test]
fn a_listed_struct_is_one_output_of_its_own_type() {
    let mut g = Out::new(OutInputs { n: 5 });
    assert_eq!(g.f(), &Foo { a: 10, junk: 105 });
    assert_eq!(g.a(), 10);
    g.set_n(6);
    assert_eq!(g.to_outputs(), OutOutputs { f: Foo { a: 12, junk: 106 }, a: 12 });
}

#[test]
fn an_update_sets_the_input() {
    let mut g = Out::new(OutInputs { n: 5 });
    assert_eq!(g.f().a, 10);
    g.update(|i| i.n *= 2);
    assert_eq!(*g.inputs(), OutInputs { n: 10 });
    assert_eq!(g.f(), &Foo { a: 20, junk: 110 });
}
