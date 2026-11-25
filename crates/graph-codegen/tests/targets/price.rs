//! Target for outputs known when compiling (rust-gaps G1):
//!
//! ```text
//! Tax:   { net: Int32, rate: 20, label: f"{rate}%", tax: net * rate / 100 };
//! Price: { n: Int32, t: Tax: { net: n }, gross: n + t.tax, double_rate: t.rate * 2,
//!          shown: t.label, fixed: (Tax: { net: 50 }).tax };
//! export Price;
//! ```
//!
//! `t.rate`, `t.label`, `double_rate`, `shown` and `fixed` are known when compiling: each is an
//! associated `const` of the struct, named by its path (`T_RATE`), of the narrowest exact type
//! that holds it (an `i32` for a whole number, `&'static str` for a text). The rest of the
//! struct is what runs: `t.tax` and `gross`, worked out from `n` with `rate` folded in.
//!
//! A known output is read the same way as one worked out as the program runs: a getter on
//! `PriceSettled` (a `const fn` that returns the constant, no field behind it). It is not a
//! field of `PriceOutputs`, which holds what each value works out: a constant is read from
//! the type (the designer, 2026-11-24). It has no `…_changed`: it never changes.
//!
//! `t` is a struct output, kept whole as a `Tax` and read by reference (`t() -> &Tax`).

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

pub use price::{Price, PriceInputs, PriceOutputs, PriceSettled, Tax};

mod price {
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
        n: i32,
        t: Tax,
        gross: Ratio<i64>,
        stale: bool,
        t_changed: bool,
        gross_changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct PriceSettled<'a> {
        g: &'a Price,
    }

    /// `t.tax`: `net * rate / 100` with `net` given `n` and `rate` 20.
    fn t_tax(n: i32) -> Ratio<i64> {
        Ratio::new(n as i64 * 20, 100)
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

        #[must_use]
        pub fn new(inputs: PriceInputs) -> Self {
            let PriceInputs { n } = inputs;
            let tax = t_tax(n);
            Self {
                n,
                t: Tax { tax },
                gross: tax + n as i64,
                stale: false,
                t_changed: false,
                gross_changed: false,
            }
        }

        /// The inputs the next `settle` works from.
        pub const fn to_inputs(&self) -> PriceInputs {
            PriceInputs { n: self.n }
        }

        /// Changes the inputs at once, as their setters would.
        pub fn update(&mut self, f: impl FnOnce(&mut PriceInputs)) {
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
        pub fn settle(&mut self) -> PriceSettled<'_> {
            self.t_changed = false;
            self.gross_changed = false;
            if self.stale {
                let tax = t_tax(self.n);
                let gross = tax + self.n as i64;
                self.t_changed = self.t.tax != tax;
                self.t.tax = tax;
                self.gross_changed = self.gross != gross;
                self.gross = gross;
                self.stale = false;
            }
            PriceSettled { g: self }
        }

        /// The outputs of the last settle.
        pub const fn settled(&self) -> PriceSettled<'_> {
            PriceSettled { g: self }
        }
    }

    impl<'a> PriceSettled<'a> {
        pub const fn t_rate(self) -> i32 {
            Price::T_RATE
        }
        pub const fn t_label(self) -> &'static str {
            Price::T_LABEL
        }
        pub const fn t(self) -> &'a Tax {
            &self.g.t
        }
        /// Whether `t` changed in the last settle.
        pub const fn t_changed(self) -> bool {
            self.g.t_changed
        }
        pub const fn gross(self) -> Ratio<i64> {
            self.g.gross
        }
        /// Whether `gross` changed in the last settle.
        pub const fn gross_changed(self) -> bool {
            self.g.gross_changed
        }
        pub const fn double_rate(self) -> i32 {
            Price::DOUBLE_RATE
        }
        pub const fn shown(self) -> &'static str {
            Price::SHOWN
        }
        pub const fn fixed(self) -> i32 {
            Price::FIXED
        }
        /// The outputs by value.
        #[must_use]
        pub const fn to_outputs(self) -> PriceOutputs {
            PriceOutputs { t: self.g.t, gross: self.g.gross }
        }
    }

    graph_runtime::impl_graph!(Price, PriceInputs, PriceOutputs, PriceSettled, Infallible, ok, Infallible, ok, view);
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
    let s = p.settle();
    assert_eq!(s.t(), &Tax { tax: Ratio::from_integer(10) });
    assert_eq!(s.gross(), Ratio::from_integer(60));
    assert_eq!((s.t_rate(), s.t_label(), s.double_rate(), s.shown(), s.fixed()), (20, "20%", 40, "20%", 10));

    p.set_n(7);
    let s = p.settle();
    assert_eq!(s.gross(), Ratio::new(42, 5));
    assert!(s.gross_changed());
    // the known ones are the same after every settle
    assert_eq!(s.fixed(), 10);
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
    p.settle();
    p.update(|i| i.n = 100);
    assert_eq!(p.to_inputs(), PriceInputs { n: 100 });
    let s = p.settle();
    assert!(s.t_changed());
    assert_eq!(s.t().tax, Ratio::from_integer(20));
}
