//! The worked examples of the earlier specification's
//! section 18, run from Rust through `graph!`.
//!
//! Changes of meaning, against the earlier notation:
//! - `{ n: n - 1, ..fib }.is` is now `(fib & { n: m - 1 }).value`: inside braces `n` is the
//!   field being written, so `{ n: n - 1 }` would be a field one less than itself (section 3);
//!   `..` copies and `&` narrows.
//! - `extern type T;` is `extern T = path;` (section 12), and a Rust function is a struct
//!   with `of` and `value`: `(summarize & { of: [orders, rates] }).value`.
//! - `NonZero` and `Keyword` are gone: `Rational & > 0` and a tag.
//! - `check` and `quot` are gone from the library; `wrap` waits for OPEN_QUESTIONS #1.
//! - `export` is gone: every name is a Rust item, and a struct Rust runs is named in upper
//!   camel case after it.

use std::cell::Cell;

fn expand(src: &str) -> String {
    graph_codegen::book_expand(src.parse().expect("tokens"), None).to_string()
}

mod fib {
    graph::graph! {
        fib: { n: Int32, value: Int & match n {
            m & < 2 => m,
            m       => (fib & { n: m - 1 }).value + (fib & { n: m - 2 }).value,
        } };
        k: (fib & { n: 20 }).value;
    }
}

#[test]
fn s18_1() {
    // (fib 30 in the earlier test; 20 keeps the compiler's work small)
    assert_eq!(fib::k, 6765);
}

#[allow(dead_code)]
mod report {
    use super::*;

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct Order {
        pub amount: i64,
        pub comment: &'static str,
    }
    pub type Rates = i64;
    pub type Style = &'static str;
    pub type Totals = i64;
    pub type Table = String;
    pub type Alerts = bool;

    thread_local! {
        static RUNS: Cell<[u32; 3]> = const { Cell::new([0; 3]) };
    }
    fn bump(i: usize) {
        RUNS.with(|r| {
            let mut v = r.get();
            v[i] += 1;
            r.set(v);
        })
    }
    pub fn take() -> [u32; 3] {
        RUNS.with(|r| r.replace([0; 3]))
    }

    pub fn summarize(orders: &graph::Vector<Order>, rates: &Rates) -> Totals {
        bump(0);
        orders.iter().map(|o| o.amount).sum::<i64>() * rates
    }
    pub fn render_table(t: &Totals, s: &Style) -> Table {
        bump(1);
        format!("{s}:{t}")
    }
    pub fn find_alerts(t: &Totals) -> Alerts {
        bump(2);
        *t > 100
    }

}

const REPORT: &str = "extern Order = crate::report::Order;
extern Rates = crate::report::Rates;
extern Style = crate::report::Style;
extern Totals = crate::report::Totals;
extern Table = crate::report::Table;
extern Alerts = crate::report::Alerts;
extern summarize: fn ([Order for _ in Finite], Rates) => Totals = crate::report::summarize;
extern render_table: fn (Totals, Style) => Table = crate::report::render_table;
extern find_alerts: fn (Totals) => Alerts = crate::report::find_alerts;
report: {
    orders: [Order for _ in Finite], rates: Rates, style: Style,
    totals: (summarize & { of: [orders, rates] }).value,
    table:  (render_table & { of: [totals, style] }).value,
    alerts: (find_alerts & { of: [totals] }).value,
};";

#[test]
#[ignore = "not built: a list of an `extern` type with no definition as an input (`[Order for _ in Finite]`)"]
fn s18_2() {
    let code = expand(REPORT);
    assert!(!code.contains("compile_error"), "{code}");
    // Run (as in spec18.rs): orders [20, 30], rates 1, style "plain" gives table
    // "plain:50", alerts false, each Rust function run once; settling again runs nothing;
    // a different style runs render_table only; an equal style runs nothing; a third
    // order of 70 runs everything and gives alerts true; orders with equal totals stop the
    // change at summarize.
    let _ = report::take;
}

mod units {
    graph::graph! {
        tag Length;
        Unit: { scale: Rational & > 0, dim: Length };
        Quantity: { value: Float64, unit: Unit };
        km: Unit & { scale: 1000, dim: Length };
        m:  Unit & { scale: 1, dim: Length };
        to: { q: Quantity, u: Unit,
              from: q.unit,
              from.dim == u.dim: true,
              factor: from.scale / u.scale,
              value: Quantity & { value: q.value * factor, unit: u } };
        km_to_m: { d: Float64, value: (to & { q: Quantity & { value: d, unit: km }, u: m }).value.value };
    }
}

#[test]
fn s18_3() {
    let mut g = units::KmToM::new(units::KmToMInputs { d: 2.5 });
    assert_eq!(*g.settle().value(), 2500.0);
}

mod flows {
    graph::graph! {
        scale_both: { a: Float64, b: Float64, double: a * 2, triple: b * 3 };
    }
}

#[test]
fn s18_4() {
    let mut g = flows::ScaleBoth::new(flows::ScaleBothInputs { a: 1.0, b: 1.0 });
    g.settle();
    g.set_a(4.0);
    let s = g.settle();
    assert_eq!((*s.double(), *s.triple()), (8.0, 3.0));
    assert!(s.double_changed());
    assert!(!s.triple_changed());
}

mod numbers {
    pub mod sum {
        graph::graph! {
            f: { a: Int32, b: Int32, value: a + b };
        }
    }
    pub mod narrowed {
        graph::graph! {
            f: { a: Int32, b: Int32, value: Int32 & match a + b {
                s & Int32 => s,
                _         => 0,
            } };
        }
    }
}

#[test]
fn s18_5() {
    let (a, b) = (i32::MAX, 1);
    // OPEN_QUESTIONS #11: the sum of two Int32s is an `Int`; today it is given an i64
    let v: i64 = *numbers::sum::F::new(numbers::sum::FInputs { a, b }).settle().value();
    assert_eq!(v, 2147483648);
    // was `check`: whether the sum fits is a `match`
    let v: i32 = *numbers::narrowed::F::new(numbers::narrowed::FInputs { a, b }).settle().value();
    assert_eq!(v, 0);
    let v: i32 = *numbers::narrowed::F::new(numbers::narrowed::FInputs { a: 2, b: 3 }).settle().value();
    assert_eq!(v, 5);
}

#[test]
#[ignore = "OPEN_QUESTIONS #1 (`wrap`'s `into`), and `floor` of an exact number not known when compiling"]
fn s18_5_wrap_and_division() {
    for src in [
        "f: { a: Int32, b: Int32, value: (wrap & { n: a + b, into: Int32 }).value };",
        "f: { a: Int32, b: Int32, value: Int64 & match b { 0 => 0, d => (a / d).floor } };",
        "f: { a: Int32, b: Int32, value: Int32 & match b { d & > 0 => (a / d).floor, _ => 0 } };",
    ] {
        let code = expand(src);
        assert!(!code.contains("compile_error") && !code.contains("`f`: E-"), "{code}");
    }
    // Run: wrap of i32::MAX + 1 is i32::MIN; i32::MIN / -1 is 2147483648 as an Int64;
    // 7 / 0 gives 0; -7 / 2 floored is -4 (the earlier `quot` gave -3).
}

#[test]
#[ignore = "not built: an output that is one of some tags (`Grade: High | Low`) as a Rust `enum` (section 12)"]
fn s18_6() {
    let code = expand(
        "Percent: Int32 & >= 0 & <= 100;
        tag High; tag Low;
        Grade: High | Low;
        grade: { p: Percent, value: Grade & match p >= 50 { true => High, _ => Low } };",
    );
    assert!(!code.contains("compile_error") && !code.contains("`grade`: E-"), "{code}");
    // Run: p 101 is refused by `new`; p 70 gives High; `set_p(-1)` is refused; p 10 gives Low.
}
