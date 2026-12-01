//! Target for a definition that may ask for its own answer with the same givens (book, "What
//! the compiler makes", a table of answers; "Not built yet": seeing that a struct that combines
//! with itself ends). The program is `PROGRAM` below.
//!
//! `hops` asks for its own `value` at `at * 2 % 7`. From 0 that ends at once, and from a
//! multiple of 7 one step later; from 1 to 6 the asks go round (1, 2, 4, 1, …) and come back
//! to givens whose answer is being worked out: that answer needs itself, so it has no value,
//! as in the evaluator. The generator cannot see that every chain of asks ends (no given is
//! less at every ask, or more at every ask), so the `fn` that recurses marks the givens it is
//! working on (`asking`, a `HashSet` the struct's getter makes afresh for each ask), and an ask
//! of givens marked is `Err`, passed on with `?`: a clean failure, where Rust's stack would
//! otherwise end. The struct's `value` and `to_outputs` are `Result`s.
//!
//! `hops` asks once, so the postlude keeps no table (`Recomputed`); with a table (`Memoized`,
//! `LRU`) the `fn` reads it first and adds to it after, as `answers.rs`, and marks beside it
//! (a table may forget, the marks may not). A definition whose chains are seen to end
//! (`fib`'s `n` is less at every ask, and a `UInt8` has a least value) pays for no marks.

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

pub use hops::*;

/// The program this is the target of.
pub const PROGRAM: &str = r#"/// How many doublings, each kept below 7, take `at` to 0: none from 0, one from a multiple
/// of 7; from 1 to 6 they go round (1, 2, 4, 1, …), and `hops` has no value.
hops: { at: UInt8, value: UInt8: match at {
    0 => 0,
    a => match (hops: { at: a * 2 % 7 }).value + 1 {
        s: UInt8 => s,
        _        => 0,
    },
} };
hops.build.visible: true;
"#;

mod hops {
    use core::convert::Infallible;
    use graph_runtime::Trap;
    use std::collections::HashSet;

    /// How many doublings, each kept below 7, take `at` to 0: none from 0, one from a multiple
    /// of 7; from 1 to 6 they go round (1, 2, 4, 1, …), and `hops` has no value.
    #[derive(Clone, Debug)]
    pub struct Hops {
        inputs: HopsInputs,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
    pub struct HopsInputs {
        pub at: u8,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct HopsOutputs {
        pub value: u8,
    }

    /// `hops`'s `value` at `at`, worked out again at each ask; `Err` when it asks for an
    /// answer it is working out (`asking`, the `at` being worked on): that answer needs itself.
    fn hops(at: u8, asking: &mut HashSet<u8>) -> Result<u8, Trap> {
        if !asking.insert(at) {
            return Err(Trap { failure: String::from("`hops`'s `value` asks for itself with the same `at`: it has no value") });
        }
        let v = if at == 0 { 0 } else { hops((u16::from(at) * 2 % 7) as u8, asking)?.checked_add(1).unwrap_or(0) };
        asking.remove(&at);
        Ok(v)
    }

    impl Hops {
        #[must_use]
        pub const fn new(inputs: HopsInputs) -> Self {
            Self { inputs }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &HopsInputs {
            &self.inputs
        }

        /// Changes the inputs at once: `f` changes any of them.
        pub fn update(&mut self, f: impl FnOnce(&mut HopsInputs)) {
            f(&mut self.inputs);
        }

        /// `update(|i| i.at = v)`.
        pub fn set_at(&mut self, v: u8) {
            self.update(|i| i.at = v)
        }

        /// `Err` where working it out asks for an answer being worked out: that answer needs
        /// itself, and has no value.
        pub fn value(&self) -> Result<u8, Trap> {
            hops(self.inputs.at, &mut HashSet::new())
        }

        /// The outputs by value; `Err` where one needs itself.
        pub fn to_outputs(&self) -> Result<HopsOutputs, Trap> {
            Ok(HopsOutputs { value: self.value()? })
        }
    }

    graph_runtime::impl_graph!(Hops, HopsInputs, HopsOutputs, Infallible, ok, trap Trap);
}

// ---------------------------------------------------------------- the scenarios
// `crates/graph/tests/all/optimizer.rs`, "an answer that needs itself"

#[cfg(test)]
mod tests {
    use super::*;
    use graph_runtime::Graph;

    #[test]
    fn hops_has_a_value_from_0_and_the_multiples_of_7_and_none_where_it_goes_round() {
        let mut g = Hops::new(HopsInputs { at: 0 });
        assert_eq!(g.value(), Ok(0));
        for at in [7, 14, 49, 252] {
            g.set_at(at);
            assert_eq!(g.value(), Ok(1), "{at}");
            assert_eq!(g.to_outputs().map(|o| o.value), Ok(1));
        }
        for at in [1, 2, 3, 4, 5, 6, 8, 255] {
            g.set_at(at);
            let e = g.value().unwrap_err();
            assert!(e.failure.contains("needs itself") || e.failure.contains("asks for itself"), "{at}: {e}");
            assert!(g.outputs().is_err());
        }
        // a failure leaves nothing behind: the next ask starts afresh
        g.set_at(7);
        assert_eq!(g.value(), Ok(1));
    }
}
