//! Target for two exports that read the same input and the same definition (the designer,
//! 2026-11-24):
//!
//! ```text
//! Pair: { x: Int32, d: x * 2, s: f"x is {x}" };
//! n: Int32;
//! A: { n, p: Pair: { x: n }, twice: p.d };
//! B: { n, q: Pair: { x: n } };
//! A.build.visible: true;
//! B.build.visible: true;
//! ```
//!
//! Each export is its own Rust struct, with its own inputs and its own state: `A`'s `n` and
//! `B`'s `n` are two values, and setting one does not change the other. What they share is
//! written once: the type `Pair` both output (the fields of a `Pair` worked out as the
//! program runs, `d` and `s`), and the step that makes the text, a plain `fn` both use,
//! outside both modules.
//!
//! Each struct keeps its `Pair` whole in a cell and its getter lends it (`p() -> &Pair`):
//! `Pair` holds a `String`, so making it allocates, and a copy would too; `to_outputs` clones
//! it. `A`'s `twice` is `p.d`, that is `n * 2`: worked out from `n` when read, without making
//! `p`'s text. Each struct is `!Sync` (its cell is a `OnceCell`); a `Sync` variant would hold
//! a `std::sync::OnceLock`, with the same code.

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

pub use a::{AInputs, AOutputs, A};
pub use b::{BInputs, BOutputs, B};

/// The fields of a `Pair` worked out as the program runs.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Pair {
    pub d: i64,
    pub s: String,
}

/// `Pair.s`, for both structs.
fn p_s(n: i32) -> String {
    format!("x is {n}")
}

mod a {
    use super::{p_s, Pair};
    use core::cell::OnceCell;
    use core::convert::Infallible;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
    pub struct AInputs {
        pub n: i32,
    }

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct AOutputs {
        pub p: Pair,
        pub twice: i64,
    }

    #[derive(Clone, Debug)]
    pub struct A {
        inputs: AInputs,
        p: OnceCell<Pair>,
    }

    // How many times `p`'s text was made on this thread, for the tests.
    #[cfg(test)]
    thread_local! {
        pub(super) static P_RUNS: core::cell::Cell<u32> = const { core::cell::Cell::new(0) };
    }

    impl A {
        /// Nothing to test, and nothing is worked out until it is read.
        #[must_use]
        pub const fn new(inputs: AInputs) -> Self {
            Self { inputs, p: OnceCell::new() }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &AInputs {
            &self.inputs
        }

        /// Changes the inputs at once (nothing here can be refused). What reads an input
        /// that changed is forgotten, to be worked out again when read.
        pub fn update(&mut self, f: impl FnOnce(&mut AInputs)) {
            let old = self.inputs;
            f(&mut self.inputs);
            if old.n != self.inputs.n {
                self.p.take();
            }
        }

        /// `update(|i| i.n = v)`.
        pub fn set_n(&mut self, v: i32) {
            self.update(|i| i.n = v);
        }

        /// `Pair: { x: n }`, kept whole: its text is made once per `n`.
        pub fn p(&self) -> &Pair {
            self.p.get_or_init(|| {
                #[cfg(test)]
                P_RUNS.with(|r| r.set(r.get() + 1));
                let n = self.inputs.n;
                Pair { d: i64::from(n) * 2, s: p_s(n) }
            })
        }

        /// `p.d`, `n * 2`: not worth a cell, and `p` is not made for it.
        pub const fn twice(&self) -> i64 {
            self.inputs.n as i64 * 2
        }

        /// The outputs by value (each worked out if it is not yet; the text is cloned).
        #[must_use]
        pub fn to_outputs(&self) -> AOutputs {
            AOutputs { p: self.p().clone(), twice: self.twice() }
        }
    }

    graph_runtime::impl_graph!(A, AInputs, AOutputs, Infallible, ok, cells [p]);
}

mod b {
    use super::{p_s, Pair};
    use core::cell::OnceCell;
    use core::convert::Infallible;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
    pub struct BInputs {
        pub n: i32,
    }

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct BOutputs {
        pub q: Pair,
    }

    #[derive(Clone, Debug)]
    pub struct B {
        inputs: BInputs,
        q: OnceCell<Pair>,
    }

    impl B {
        /// Nothing to test, and nothing is worked out until it is read.
        #[must_use]
        pub const fn new(inputs: BInputs) -> Self {
            Self { inputs, q: OnceCell::new() }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &BInputs {
            &self.inputs
        }

        /// Changes the inputs at once (nothing here can be refused). What reads an input
        /// that changed is forgotten, to be worked out again when read.
        pub fn update(&mut self, f: impl FnOnce(&mut BInputs)) {
            let old = self.inputs;
            f(&mut self.inputs);
            if old.n != self.inputs.n {
                self.q.take();
            }
        }

        /// `update(|i| i.n = v)`.
        pub fn set_n(&mut self, v: i32) {
            self.update(|i| i.n = v);
        }

        /// `Pair: { x: n }`, kept whole: its text is made once per `n`.
        pub fn q(&self) -> &Pair {
            self.q.get_or_init(|| {
                let n = self.inputs.n;
                Pair { d: i64::from(n) * 2, s: p_s(n) }
            })
        }

        /// The outputs by value (each worked out if it is not yet; the text is cloned).
        #[must_use]
        pub fn to_outputs(&self) -> BOutputs {
            BOutputs { q: self.q().clone() }
        }
    }

    graph_runtime::impl_graph!(B, BInputs, BOutputs, Infallible, ok, cells [q]);
}

// ---------------------------------------------------------------- the scenarios

#[test]
fn two_exports_keep_their_own_inputs_and_share_a_type() {
    let mut a = A::new(AInputs { n: 1 });
    let b = B::new(BInputs { n: 1 });
    a.set_n(4);
    let (sa, sb) = (a.to_outputs(), b.to_outputs());
    assert_eq!(sa, AOutputs { p: Pair { d: 8, s: "x is 4".into() }, twice: 8 });
    // setting `A`'s `n` left `B`'s as it was
    assert_eq!(sb.q, Pair { d: 2, s: "x is 1".into() });
    // one type: a `Pair` of one is a `Pair` of the other
    let same: Pair = sb.q;
    assert_ne!(sa.p, same);
}

#[test]
fn an_update_sets_one_structs_input() {
    let mut a = A::new(AInputs { n: 1 });
    assert_eq!(a.p().s, "x is 1");
    a.update(|i| i.n = 3);
    assert_eq!(*a.inputs(), AInputs { n: 3 });
    assert_eq!(a.p(), &Pair { d: 6, s: "x is 3".into() });
    assert_eq!(a.twice(), 6);
    let mut b = B::new(BInputs { n: 3 });
    b.update(|i| i.n = 3);
    assert_eq!(b.q().s, "x is 3");
}

/// Reading `twice` makes no text; reading `p` makes it once, and it is kept until `n`
/// changes; an `update` that changes nothing forgets nothing.
#[test]
fn reading_one_output_works_out_only_its_steps() {
    let start = a::P_RUNS.with(core::cell::Cell::get);
    let runs = || a::P_RUNS.with(core::cell::Cell::get) - start;
    let mut g = A::new(AInputs { n: 2 });
    assert_eq!(g.twice(), 4);
    assert_eq!(runs(), 0, "`twice` does not make `p`");
    assert_eq!(g.p().s, "x is 2");
    assert_eq!(g.p().d, 4);
    assert_eq!(runs(), 1);
    g.update(|i| i.n = 2);
    let _ = g.to_outputs();
    assert_eq!(runs(), 1, "given as it was: nothing forgotten");
    g.set_n(5);
    assert_eq!(g.twice(), 10);
    assert_eq!(runs(), 1, "forgotten, and not made again until read");
    assert_eq!(g.p().s, "x is 5");
    assert_eq!(runs(), 2);
}
