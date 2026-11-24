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
//! `PriceSettled` (a `const fn` that returns the constant, no field behind it), and a field of
//! `PriceOutputs`, filled in from the constant, so that `PriceOutputs` is the whole list of
//! the struct's outputs. It has no `…_changed`: it never changes.

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

pub use price::{Price, PriceInputs, PriceOutputs, PriceSettled};

mod price {
    use core::convert::Infallible;
    use graph_std::Ratio;

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct PriceInputs {
        pub n: i32,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct PriceOutputs {
        pub t_rate: i32,
        pub t_label: &'static str,
        pub t_tax: Ratio<i64>,
        pub gross: Ratio<i64>,
        pub double_rate: i32,
        pub shown: &'static str,
        pub fixed: i32,
    }

    #[derive(Clone, Debug)]
    pub struct Price {
        n: i32,
        t_tax: Ratio<i64>,
        gross: Ratio<i64>,
        stale: bool,
        t_tax_changed: bool,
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
            let t_tax = t_tax(n);
            Self {
                n,
                t_tax,
                gross: t_tax + n as i64,
                stale: false,
                t_tax_changed: false,
                gross_changed: false,
            }
        }

        /// Sets `n`; the next `settle` reports what it reaches.
        pub fn set_n(&mut self, v: i32) {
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
            self.t_tax_changed = false;
            self.gross_changed = false;
            if self.stale {
                let t_tax = t_tax(self.n);
                let gross = t_tax + self.n as i64;
                self.t_tax_changed = self.t_tax != t_tax;
                self.t_tax = t_tax;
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

    impl PriceSettled<'_> {
        pub const fn t_rate(self) -> i32 {
            Price::T_RATE
        }
        pub const fn t_label(self) -> &'static str {
            Price::T_LABEL
        }
        pub const fn t_tax(self) -> Ratio<i64> {
            self.g.t_tax
        }
        /// Whether `t_tax` changed in the last settle.
        pub const fn t_tax_changed(self) -> bool {
            self.g.t_tax_changed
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
            PriceOutputs {
                t_rate: Price::T_RATE,
                t_label: Price::T_LABEL,
                t_tax: self.g.t_tax,
                gross: self.g.gross,
                double_rate: Price::DOUBLE_RATE,
                shown: Price::SHOWN,
                fixed: Price::FIXED,
            }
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
    assert_eq!(s.t_tax(), Ratio::from_integer(10));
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
fn outputs_list_every_output() {
    use graph_runtime::Graph;
    use graph_std::Ratio;
    let out = Price::eval(PriceInputs { n: 100 }).unwrap();
    assert_eq!(
        out,
        PriceOutputs {
            t_rate: 20,
            t_label: "20%",
            t_tax: Ratio::from_integer(20),
            gross: Ratio::from_integer(120),
            double_rate: 40,
            shown: "20%",
            fixed: 10,
        }
    );
}
