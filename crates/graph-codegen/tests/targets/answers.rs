//! Target for a definition whose answers for many givens are kept in a table
//! (`build.memoize: LRU: { capacity }`; book, "What the compiler makes", `memoize`;
//! DESIGN_OPTIMIZER.md section 5; OPEN_QUESTIONS 114). The program is `PROGRAM` below.
//!
//! `fib` asks for its own `value` at `n - 1` and `n - 2` as the program runs: a free `fn`
//! that recurses, as a Rust programmer writes it, given the table it keeps its answers in,
//! keyed by its givens (`n`). The table is graph-std's `Lru` of the capacity the program
//! says: answers past it are forgotten, least recently used first, and worked out again when
//! asked. `Memoized` would keep every answer (a `HashMap`), `Recomputed` none (the `fn` with
//! no table).
//!
//! The struct keeps the table in a `RefCell`, read through a method of its own (`self.fib`):
//! the table is borrowed only while that method runs, after its givens are worked out, so a
//! getter that asks twice (`fib(n - 1)` and `fib(n - 2)`) never holds two borrows.
//!
//! A definition that asks for itself with the same givens never ends in Rust, as in the
//! language: such a struct builds without the check (book, "Not built yet": seeing that a
//! struct that combines with itself ends, when its givens arrive while the program runs).

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

pub use fib::*;

/// The program this is the target of.
pub const PROGRAM: &str = r#"/// The Fibonacci number of `n`, or 0 past what a `UInt64` holds.
fib: { n: UInt8, value: UInt64: match n {
    m: < 2 => m,
    m      => match (fib: { n: m - 1 }).value + (fib: { n: m - 2 }).value {
        s: UInt64 => s,
        _         => 0,
    },
} };
fib.build.visible: true;
fib.build.memoize: LRU: { capacity: 1000 };
"#;

mod fib {
    use core::cell::RefCell;
    use core::convert::Infallible;
    use graph_std::Lru;

    /// The Fibonacci number of `n`, or 0 past what a `UInt64` holds.
    #[derive(Clone, Debug)]
    pub struct Fib {
        inputs: FibInputs,
        /// `fib`'s answers, by `n`: the 1000 most recently used.
        fib: RefCell<Lru<u8, u64>>,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
    pub struct FibInputs {
        pub n: u8,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct FibOutputs {
        pub value: u64,
    }

    /// `fib`'s `value` at `n`: kept in `answers`, by `n`.
    fn fib(n: u8, answers: &mut Lru<u8, u64>) -> u64 {
        if let Some(v) = answers.get(&n) {
            return *v;
        }
        let v = if n < 2 { n as u64 } else { fib(n - 1, answers).checked_add(fib(n - 2, answers)).unwrap_or(0) };
        answers.insert(n, v);
        v
    }

    impl Fib {
        #[must_use]
        pub fn new(inputs: FibInputs) -> Self {
            Self { inputs, fib: RefCell::new(Lru::new(1000)) }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &FibInputs {
            &self.inputs
        }

        /// Changes the inputs at once (the answers `fib` keeps stay: they hold for any `n`).
        pub fn update(&mut self, f: impl FnOnce(&mut FibInputs)) {
            f(&mut self.inputs);
        }

        /// `update(|i| i.n = v)`.
        pub fn set_n(&mut self, v: u8) {
            self.update(|i| i.n = v)
        }

        /// `fib`'s `value` at `n`, from the answers it keeps.
        fn fib(&self, n: u8) -> u64 {
            fib(n, &mut self.fib.borrow_mut())
        }

        /// `fib`'s own answer at the `n` given: kept with its others, so no cell of its own.
        pub fn value(&self) -> u64 {
            self.fib(self.inputs.n)
        }

        /// The outputs by value (each worked out if it is not yet).
        #[must_use]
        pub fn to_outputs(&self) -> FibOutputs {
            FibOutputs { value: self.value() }
        }
    }

    graph_runtime::impl_graph!(Fib, FibInputs, FibOutputs, Infallible, ok);
}

// ---------------------------------------------------------------- the scenarios
// `crates/graph/tests/all/optimizer.rs`, "answers"

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_n_gives_its_fibonacci_number_and_0_past_u64() {
        let mut g = Fib::new(FibInputs { n: 10 });
        assert_eq!(g.value(), 55);
        for n in [0, 1, 2, 50, 93, 94, 95, 200, 255, 3] {
            g.set_n(n);
            let want = by_loop(n);
            assert_eq!(g.value(), want, "{n}");
            assert_eq!(g.to_outputs().value, want);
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
