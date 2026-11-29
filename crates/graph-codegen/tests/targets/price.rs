//! Target for outputs known when compiling (rust-gaps G1):
//!
//! ```text
//! Tax:   { net: Int32, rate: 20, label: f"{rate}%", tax: net * rate / 100 };
//! Price: { n: Int32, t: Tax: { net: n }, gross: n + t.tax, double_rate: t.rate * 2,
//!          shown: t.label, fixed: (Tax: { net: 50 }).tax };
//! Price.build.visible: true;
//! ```
//!
//! `t.rate`, `t.label`, `double_rate`, `shown` and `fixed` are known when compiling: each is an
//! associated `const` of the struct, named by its path (`T_RATE`), of the narrowest exact type
//! that holds it (an `i32` for a whole number, `&'static str` for a text). The rest of the
//! struct is what runs: `t.tax` and `gross`, worked out from `n` with `rate` folded in.
//!
//! A known output is read the same way as one worked out as the program runs: a getter (a
//! `const fn` that returns the constant, no field behind it). It is not a field of
//! `PriceOutputs`, which holds what each value works out: a constant is read from the type
//! (the designer, 2026-11-24).
//!
//! `t` is a struct output, kept whole as a `Tax` in a cell and lent by reference (`t() ->
//! &Tax`); making its `Ratio` reduces a fraction, so it is worth keeping. `gross` is one
//! addition to `t.tax`, worked out when read through `t()`: reading `gross` works out `t`
//! (once) and nothing else. A `Price` is `!Sync` (its cell is a `OnceCell`); a `Sync`
//! variant would hold a `std::sync::OnceLock`, with the same code.

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

/// Exact numbers are graph-std's `rational` feature: named, so that a crate
/// without it is told which to switch on.
const _: graph_std::RationalFeature = graph_std::RationalFeature;

pub use price::{Price, PriceInputs, PriceOutputs, Tax};

mod price {
    use core::cell::OnceCell;
    use core::convert::Infallible;
    use graph_std::Ratio;

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct PriceInputs {
        pub n: i32,
    }

    /// The fields of a `Tax` worked out as the program runs: its `rate` and `label` are
    /// known, constants of `Price`, and its `net` is what Rust gave.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct Tax {
        pub tax: Ratio<i64>,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct PriceOutputs {
        pub t: Tax,
        pub gross: Ratio<i64>,
    }

    #[derive(Clone, Debug)]
    pub struct Price {
        inputs: PriceInputs,
        t: OnceCell<Tax>,
    }

    // How many times `t` was worked out on this thread, for the tests.
    #[cfg(test)]
    thread_local! {
        pub(super) static T_RUNS: core::cell::Cell<u32> = const { core::cell::Cell::new(0) };
    }

    impl Price {
        /// `t.rate`, known.
        pub const T_RATE: i32 = 20;
        /// `t.label`, known.
        pub const T_LABEL: &'static str = "20%";
        /// `double_rate`, known.
        pub const DOUBLE_RATE: i32 = 40;
        /// `shown`, known.
        pub const SHOWN: &'static str = "20%";
        /// `fixed`, known.
        pub const FIXED: i32 = 10;

        /// Nothing to test, and nothing is worked out until it is read.
        #[must_use]
        pub const fn new(inputs: PriceInputs) -> Self {
            Self { inputs, t: OnceCell::new() }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &PriceInputs {
            &self.inputs
        }

        /// Changes the inputs at once (nothing here can be refused). What reads an input
        /// that changed is forgotten, to be worked out again when read.
        pub fn update(&mut self, f: impl FnOnce(&mut PriceInputs)) {
            let old = self.inputs;
            f(&mut self.inputs);
            if old.n != self.inputs.n {
                self.t.take();
            }
        }

        /// `update(|i| i.n = v)`.
        pub fn set_n(&mut self, v: i32) {
            self.update(|i| i.n = v);
        }

        pub const fn t_rate(&self) -> i32 {
            Self::T_RATE
        }
        pub const fn t_label(&self) -> &'static str {
            Self::T_LABEL
        }

        /// `t.tax` is `net * rate / 100` with `net` given `n` and `rate` 20.
        pub fn t(&self) -> &Tax {
            self.t.get_or_init(|| {
                #[cfg(test)]
                T_RUNS.with(|r| r.set(r.get() + 1));
                Tax { tax: Ratio::new(i64::from(self.inputs.n) * 20, 100) }
            })
        }

        /// `n + t.tax`: one addition, not worth a cell.
        pub fn gross(&self) -> Ratio<i64> {
            self.t().tax + i64::from(self.inputs.n)
        }

        pub const fn double_rate(&self) -> i32 {
            Self::DOUBLE_RATE
        }
        pub const fn shown(&self) -> &'static str {
            Self::SHOWN
        }
        pub const fn fixed(&self) -> i32 {
            Self::FIXED
        }

        /// The outputs by value (each worked out if it is not yet).
        #[must_use]
        pub fn to_outputs(&self) -> PriceOutputs {
            PriceOutputs { t: *self.t(), gross: self.gross() }
        }
    }

    graph_runtime::impl_graph!(Price, PriceInputs, PriceOutputs, Infallible, ok, cells [t]);
}

// ---------------------------------------------------------------- the scenarios

#[test]
fn known_outputs_are_constants_read_like_the_others() {
    use graph_std::Ratio;
    // usable where a constant is needed
    const RATE: i32 = Price::T_RATE;
    const SHOWN: &str = Price::SHOWN;
    assert_eq!((RATE, SHOWN), (20, "20%"));
    assert_eq!((Price::DOUBLE_RATE, Price::FIXED, Price::T_LABEL), (40, 10, "20%"));

    let mut p = Price::new(PriceInputs { n: 50 });
    assert_eq!(p.t(), &Tax { tax: Ratio::from_integer(10) });
    assert_eq!(p.gross(), Ratio::from_integer(60));
    assert_eq!((p.t_rate(), p.t_label(), p.double_rate(), p.shown(), p.fixed()), (20, "20%", 40, "20%", 10));

    p.set_n(7);
    assert_eq!(p.gross(), Ratio::new(42, 5));
    // the known ones are the same whatever the inputs
    assert_eq!(p.fixed(), 10);
}

#[test]
fn outputs_hold_what_each_value_works_out() {
    use graph_runtime::Graph;
    use graph_std::Ratio;
    let out = Price::eval(PriceInputs { n: 100 }).unwrap();
    assert_eq!(
        out,
        PriceOutputs { t: Tax { tax: Ratio::from_integer(20) }, gross: Ratio::from_integer(120) }
    );
}

#[test]
fn an_update_sets_the_input() {
    use graph_std::Ratio;
    let mut p = Price::new(PriceInputs { n: 50 });
    assert_eq!(p.t().tax, Ratio::from_integer(10));
    p.update(|i| i.n = 100);
    assert_eq!(*p.inputs(), PriceInputs { n: 100 });
    assert_eq!(p.t().tax, Ratio::from_integer(20));
}

/// Reading `gross` works out the step it reads, `t`, once; reading `t` then works nothing
/// out; a known output works nothing out; an `update` that changes nothing forgets nothing.
#[test]
fn reading_an_output_works_out_only_its_steps() {
    let start = price::T_RUNS.with(core::cell::Cell::get);
    let runs = || price::T_RUNS.with(core::cell::Cell::get) - start;
    let mut p = Price::new(PriceInputs { n: 50 });
    assert_eq!((p.fixed(), p.shown()), (10, "20%"));
    assert_eq!(runs(), 0);
    let _ = p.gross();
    assert_eq!(runs(), 1, "`gross` reads `t`");
    let _ = (p.t(), p.gross(), p.to_outputs());
    assert_eq!(runs(), 1, "kept");
    p.set_n(50);
    let _ = p.gross();
    assert_eq!(runs(), 1, "given as it was: nothing forgotten");
    p.set_n(51);
    assert_eq!(runs(), 1, "forgetting works nothing out");
    let _ = p.t();
    assert_eq!(runs(), 2);
}
