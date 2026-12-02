//! Target for a rule that reads its own members only a few keys back, read at a key from Rust
//! (book, "Members at a key", "A recurrence in a loop"; DESIGN_OPTIMIZER §7, folds). The
//! program is `PROGRAM` below.
//!
//! `fib` reads its members at `n - 1` and `n - 2`, `steps` at `n - 1` and `n - 3`: each is a
//! recurrence with a fixed window (2 and 3), over keys that are every whole number from 0 on.
//! `postlude.folds` chooses, left alone, to work the member at `n` out as a Rust programmer
//! writes a recurrence: one loop from the least key up to `n`, keeping only the window of
//! members before the one being worked out, in locals. No table, no recursion: constant
//! memory, and `n` as large as a `u16` holds costs `n` steps of the loop.
//!
//! The first keys (`0`, `1` for `fib`; `0`, `1`, `2` for `steps`) are the arms that read no
//! member; the loop works them out as the others, from the same `match`, and the locals they
//! leave are what the later keys read. Before the loop the locals hold 0, which no arm reads
//! (each read is of a key the loop has passed: the rule's last arm reads only keys of at
//! least 0, as the `match` narrows `n`).
//!
//! Each step does what the program says past what a `UInt64` holds: a sum that does not fit
//! is 0 (`checked_add`, as everywhere a sum is narrowed to a sized set).
//!
//! With `build.memoize: Memoized` (or `LRU`, or `Recomputed`) the rule is made as it says
//! instead: a `fn` that recurses with a table (`rule_answers.rs`).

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
        _ => match fib[n - 1] + fib[n - 2] { s: UInt64 => s, _ => 0 },
    }
    for n in Nat
};
/// Each member twice the one before it and the one three before it, or 0 past what a
/// `UInt64` holds.
steps: {
    n: UInt64: match n {
        0 => 1,
        1 => 1,
        2 => 2,
        _ => match 2 * steps[n - 1] + steps[n - 3] { s: UInt64 => s, _ => 0 },
    }
    for n in Nat
};
/// The members of `fib` and `steps` at `n`.
nth: { n: UInt16, number: fib[n], stepped: steps[n] };
nth.build.visible: true;
"#;

mod nth {
    use core::convert::Infallible;

    /// The members of `fib` and `steps` at `n`.
    #[derive(Clone, Debug)]
    pub struct Nth {
        inputs: NthInputs,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
    pub struct NthInputs {
        pub n: u16,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct NthOutputs {
        pub number: u64,
        pub stepped: u64,
    }

    /// `fib`'s member at `at`: worked out for each `n` from 0 up to `at`, each from the two
    /// before it, which are all that is kept (`back1` is `fib[n - 1]`, `back2` `fib[n - 2]`).
    fn fib(at: u16) -> u64 {
        let (mut back1, mut back2) = (0u64, 0u64);
        for n in 0..=at {
            let v = match n {
                0 => 0,
                1 => 1,
                _ => back1.checked_add(back2).unwrap_or(0),
            };
            (back1, back2) = (v, back1);
        }
        back1
    }

    /// `steps`'s member at `at`: worked out for each `n` from 0 up to `at`, each from the three
    /// before it (`back1` is `steps[n - 1]`, …, `back3` `steps[n - 3]`).
    fn steps(at: u16) -> u64 {
        let (mut back1, mut back2, mut back3) = (0u64, 0u64, 0u64);
        for n in 0..=at {
            let v = match n {
                0 => 1,
                1 => 1,
                2 => 2,
                _ => 2u64.checked_mul(back1).and_then(|d| d.checked_add(back3)).unwrap_or(0),
            };
            (back1, back2, back3) = (v, back1, back2);
        }
        back1
    }

    impl Nth {
        #[must_use]
        pub const fn new(inputs: NthInputs) -> Self {
            Self { inputs }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &NthInputs {
            &self.inputs
        }

        /// Changes the inputs at once.
        pub fn update(&mut self, f: impl FnOnce(&mut NthInputs)) {
            f(&mut self.inputs);
        }

        /// `update(|i| i.n = v)`.
        pub fn set_n(&mut self, v: u16) {
            self.update(|i| i.n = v)
        }

        /// `fib[n]`.
        pub fn number(&self) -> u64 {
            fib(self.inputs.n)
        }

        /// `steps[n]`.
        pub fn stepped(&self) -> u64 {
            steps(self.inputs.n)
        }

        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(&self) -> NthOutputs {
            NthOutputs { number: self.number(), stepped: self.stepped() }
        }
    }

    graph_runtime::impl_graph!(Nth, NthInputs, NthOutputs, Infallible, ok);
}

// ---------------------------------------------------------------- the scenarios
// `crates/graph/tests/all/optimizer.rs`, "a recurrence folded into a loop"

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_n_gives_its_members_and_0_past_u64() {
        let (fibs, stepss) = (by_table(1, |v, k| v[k - 1].checked_add(v[k - 2]).unwrap_or(0)), by_table(2, |v, k| {
            2u64.checked_mul(v[k - 1]).and_then(|d| d.checked_add(v[k - 3])).unwrap_or(0)
        }));
        let mut g = Nth::new(NthInputs { n: 10 });
        assert_eq!(g.number(), 55);
        assert_eq!(g.stepped(), stepss[10]);
        for n in [0, 1, 2, 3, 50, 93, 94, 95, 200, 1000, 65535, 7] {
            g.set_n(n);
            assert_eq!(g.number(), fibs[n as usize], "{n}");
            assert_eq!(g.stepped(), stepss[n as usize], "{n}");
            assert_eq!(g.to_outputs(), NthOutputs { number: fibs[n as usize], stepped: stepss[n as usize] });
        }
    }

    /// Every member up to `u16::MAX`, kept in a table: the first ones as the program's first
    /// arms say (`fib`: 0, 1; `steps`: 1, 1, 2), each later one from `step`.
    fn by_table(last_base: usize, step: impl Fn(&[u64], usize) -> u64) -> Vec<u64> {
        let base: &[u64] = if last_base == 1 { &[0, 1] } else { &[1, 1, 2] };
        let mut v = base.to_vec();
        for k in v.len()..=u16::MAX as usize {
            let x = step(&v, k);
            v.push(x);
        }
        v
    }
}
