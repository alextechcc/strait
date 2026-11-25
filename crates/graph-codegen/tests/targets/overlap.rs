//! Target for two exports that read the same input and the same definition (the designer,
//! 2026-11-24):
//!
//! ```text
//! Pair: { x: Int32, d: x * 2, s: f"x is {x}" };
//! n: Int32;
//! A: { n, p: Pair: { x: n }, twice: p.d };
//! B: { n, q: Pair: { x: n } };
//! export A;
//! export B;
//! ```
//!
//! Each export is its own Rust struct, with its own inputs and its own state: `A`'s `n` and
//! `B`'s `n` are two values, and setting one does not change the other. What they share is
//! written once: the type `Pair` both output (the fields of a `Pair` worked out as the
//! program runs, `d` and `s`), and the step that makes the text, a plain `fn` both use,
//! outside both modules.
//!
//! Each struct keeps its `Pair` whole and its getter returns it by reference (`p() ->
//! &Pair`): `Pair` holds a `String`, so a copy would allocate. `to_outputs` clones it.

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

pub use a::{AInputs, AOutputs, ASettled, A};
pub use b::{BInputs, BOutputs, BSettled, B};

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
        n: i32,
        p: Pair,
        stale: bool,
        p_d_changed: bool,
        p_s_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct ASettled<'a> {
        g: &'a A,
    }

    impl A {
        #[must_use]
        pub fn new(inputs: AInputs) -> Self {
            let n = inputs.n;
            Self {
                n,
                p: Pair { d: n as i64 * 2, s: p_s(n) },
                stale: false,
                p_d_changed: false,
                p_s_changed: false,
            }
        }

        /// The inputs the next `settle` works from.
        pub const fn to_inputs(&self) -> AInputs {
            AInputs { n: self.n }
        }

        /// Changes the inputs at once, as their setters would.
        pub fn update(&mut self, f: impl FnOnce(&mut AInputs)) {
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
        pub fn settle(&mut self) -> ASettled<'_> {
            self.p_d_changed = false;
            self.p_s_changed = false;
            if self.stale {
                let d = self.n as i64 * 2;
                let s = p_s(self.n);
                self.p_d_changed = self.p.d != d;
                self.p.d = d;
                self.p_s_changed = self.p.s != s;
                if self.p_s_changed {
                    self.p.s = s;
                }
                self.stale = false;
            }
            ASettled { g: self }
        }

        /// The outputs of the last settle.
        pub const fn settled(&self) -> ASettled<'_> {
            ASettled { g: self }
        }
    }

    impl<'a> ASettled<'a> {
        pub const fn p(self) -> &'a Pair {
            &self.g.p
        }
        /// Whether `p` changed in the last settle.
        pub const fn p_changed(self) -> bool {
            self.g.p_d_changed || self.g.p_s_changed
        }
        pub const fn twice(self) -> i64 {
            self.g.p.d
        }
        /// Whether `twice` changed in the last settle.
        pub const fn twice_changed(self) -> bool {
            self.g.p_d_changed
        }
        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(self) -> AOutputs {
            AOutputs { p: self.g.p.clone(), twice: self.g.p.d }
        }
    }

    graph_runtime::impl_graph!(A, AInputs, AOutputs, ASettled, Infallible, ok, Infallible, ok, view);
}

mod b {
    use super::{p_s, Pair};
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
        n: i32,
        q: Pair,
        stale: bool,
        q_d_changed: bool,
        q_s_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct BSettled<'a> {
        g: &'a B,
    }

    impl B {
        #[must_use]
        pub fn new(inputs: BInputs) -> Self {
            let n = inputs.n;
            Self {
                n,
                q: Pair { d: n as i64 * 2, s: p_s(n) },
                stale: false,
                q_d_changed: false,
                q_s_changed: false,
            }
        }

        /// The inputs the next `settle` works from.
        pub const fn to_inputs(&self) -> BInputs {
            BInputs { n: self.n }
        }

        /// Changes the inputs at once, as their setters would.
        pub fn update(&mut self, f: impl FnOnce(&mut BInputs)) {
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
        pub fn settle(&mut self) -> BSettled<'_> {
            self.q_d_changed = false;
            self.q_s_changed = false;
            if self.stale {
                let d = self.n as i64 * 2;
                let s = p_s(self.n);
                self.q_d_changed = self.q.d != d;
                self.q.d = d;
                self.q_s_changed = self.q.s != s;
                if self.q_s_changed {
                    self.q.s = s;
                }
                self.stale = false;
            }
            BSettled { g: self }
        }

        /// The outputs of the last settle.
        pub const fn settled(&self) -> BSettled<'_> {
            BSettled { g: self }
        }
    }

    impl<'a> BSettled<'a> {
        pub const fn q(self) -> &'a Pair {
            &self.g.q
        }
        /// Whether `q` changed in the last settle.
        pub const fn q_changed(self) -> bool {
            self.g.q_d_changed || self.g.q_s_changed
        }
        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(self) -> BOutputs {
            BOutputs { q: self.g.q.clone() }
        }
    }

    graph_runtime::impl_graph!(B, BInputs, BOutputs, BSettled, Infallible, ok, Infallible, ok, view);
}

// ---------------------------------------------------------------- the scenarios

#[test]
fn two_exports_keep_their_own_inputs_and_share_a_type() {
    let mut a = A::new(AInputs { n: 1 });
    let mut b = B::new(BInputs { n: 1 });
    a.set_n(4);
    let (sa, sb) = (a.settle().to_outputs(), b.settle().to_outputs());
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
    a.settle();
    a.update(|i| i.n = 3);
    assert_eq!(a.to_inputs(), AInputs { n: 3 });
    let s = a.settle();
    assert_eq!(s.p(), &Pair { d: 6, s: "x is 3".into() });
    assert!(s.p_changed() && s.twice_changed());
    let mut b = B::new(BInputs { n: 3 });
    b.update(|i| i.n = 3);
    assert!(!b.is_stale());
    assert_eq!(b.settle().q().s, "x is 3");
}
