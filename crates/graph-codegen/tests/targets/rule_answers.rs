//! Target for a rule that reads its own members at a key from Rust (book, "Members at a
//! key"; OPEN_QUESTIONS 139). The program is `PROGRAM` below.
//!
//! `fib` is a rule over `Nat`: its member at `n` reads its members at `n - 1` and `n - 2`.
//! `nth` reads it at an `n` Rust gives, so the rule is a free `fn` that recurses, as a Rust
//! programmer writes it, and `nth`'s `number` is that `fn` at `n`. The rule says the set of
//! its members, `UInt64`, so the `fn` returns a `u64`: that set is what lets its answer be
//! known before it is worked out (a rule that reads itself and says no set is refused).
//!
//! The program asks for every answer to be kept (`build.memoize: Memoized`), so the `fn` is
//! given a `HashMap` of them by `n`, which the struct keeps in a `RefCell` and lends through a
//! method of its own (`self.fib`), as for a struct that combines with itself (`answers.rs`).
//! Without the setting the `fn` keeps nothing (`Recomputed`).
//!
//! Every chain of `fib`'s reads ends (`n` is less at every read, and a `UInt8` has a least
//! value), so it pays for no check (`answers_itself.rs`).

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

pub use nth::*;

/// The program this is the target of.
pub const PROGRAM: &str = r#"/// The Fibonacci numbers, each the member of `fib` at its position, or 0 past what a
/// `UInt64` holds.
fib: {
    n: UInt64: match n {
        0 => 0,
        1 => 1,
        m => match fib[m - 1] + fib[m - 2] { s: UInt64 => s, _ => 0 },
    }
    for n in Nat
};
fib.build.memoize: Memoized;
/// The Fibonacci number at `n`.
nth: { n: UInt8, number: fib[n] };
nth.build.visible: true;
"#;

mod nth {
    use core::cell::RefCell;
    use core::convert::Infallible;
    use std::collections::HashMap;

    /// The Fibonacci number at `n`.
    #[derive(Clone, Debug)]
    pub struct Nth {
        inputs: NthInputs,
        /// `fib`'s answers, by `n`: every one.
        fib: RefCell<HashMap<u8, u64>>,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
    pub struct NthInputs {
        pub n: u8,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct NthOutputs {
        pub number: u64,
    }

    /// `fib`'s member at `n`: kept in `answers`, by `n`.
    fn fib(n: u8, answers: &mut HashMap<u8, u64>) -> u64 {
        if let Some(v) = answers.get(&n) {
            return *v;
        }
        let v = match n {
            0 => 0,
            1 => 1,
            m => fib(m - 1, answers).checked_add(fib(m - 2, answers)).unwrap_or(0),
        };
        answers.insert(n, v);
        v
    }

    impl Nth {
        #[must_use]
        pub fn new(inputs: NthInputs) -> Self {
            Self { inputs, fib: RefCell::new(HashMap::new()) }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &NthInputs {
            &self.inputs
        }

        /// Changes the inputs at once (the answers `fib` keeps stay: they hold for any `n`).
        pub fn update(&mut self, f: impl FnOnce(&mut NthInputs)) {
            f(&mut self.inputs);
        }

        /// `update(|i| i.n = v)`.
        pub fn set_n(&mut self, v: u8) {
            self.update(|i| i.n = v)
        }

        /// `fib`'s member at `n`, from the answers it keeps.
        fn fib(&self, n: u8) -> u64 {
            fib(n, &mut self.fib.borrow_mut())
        }

        /// `fib[n]`: kept with `fib`'s other answers, so no cell of its own.
        pub fn number(&self) -> u64 {
            self.fib(self.inputs.n)
        }

        /// The outputs by value (each worked out if it is not yet).
        #[must_use]
        pub fn to_outputs(&self) -> NthOutputs {
            NthOutputs { number: self.number() }
        }
    }

    graph_runtime::impl_graph!(Nth, NthInputs, NthOutputs, Infallible, ok);
}

// ---------------------------------------------------------------- the scenarios
// `crates/graph/tests/all/optimizer.rs`, "a rule that reads its own members"

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_n_gives_its_fibonacci_number_and_0_past_u64() {
        let mut g = Nth::new(NthInputs { n: 10 });
        assert_eq!(g.number(), 55);
        for n in [0, 1, 2, 50, 93, 94, 95, 200, 255, 3] {
            g.set_n(n);
            let want = by_loop(n);
            assert_eq!(g.number(), want, "{n}");
            assert_eq!(g.to_outputs().number, want);
        }
    }

    /// The Fibonacci numbers in a loop, as the program says them past 93: a sum past `u64`
    /// is 0, and later sums add that 0.
    fn by_loop(n: u8) -> u64 {
        let mut v: Vec<u64> = vec![0, 1];
        for k in 2..=n as usize {
            v.push(v[k - 1].checked_add(v[k - 2]).unwrap_or(0));
        }
        v[n as usize]
    }
}
