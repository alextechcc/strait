//! The worked examples of the earlier specification's
//! section 18, run from Rust through `graph!`.
//!
//! Changes of meaning, against the earlier notation:
//! - `{ n: n - 1, ..fib }.is` is now `(fib: { n: m - 1 }).value`: inside braces `n` is the
//!   field being written, so `{ n: n - 1 }` would be a field one less than itself (section 3);
//!   `..` copies and `:` narrows.
//! - `extern type T;` is `extern T = path;` (section 12), and a Rust function is a struct
//!   with `inputs` and `value`: `(summarize: { inputs: [orders, rates] }).value`.
//! - `NonZero` and `Keyword` are gone: `Rational: > 0` and a tag.
//! - `check` and `quot` are gone from the library; `wrap` waits for OPEN_QUESTIONS #1.
//! - `export` is gone: every name is a Rust item, and a struct Rust runs is named in upper
//!   camel case after it.

use std::cell::Cell;

fn expand(src: &str) -> String {
    graph_codegen::expand(
        graph_compiler::Source::tokens(src.parse().expect("tokens")).relative_to(None),
        graph_codegen::Tooling::With,
    )
    .to_string()
}

mod fib {
    graph::graph! {
        fib: { n: Int32, value: Int: match n {
            m: < 2 => m,
            m       => (fib: { n: m - 1 }).value + (fib: { n: m - 2 }).value,
        } };
        k: (fib: { n: 20 }).value;
        k.build.visible: true;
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

    pub fn summarize(orders: &graph::graph_std::VecList<Order>, rates: &Rates) -> Totals {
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

mod report_graph {
    graph::graph! {
        extern Order = crate::worked_examples_rust::report::Order;
        extern Rates = crate::worked_examples_rust::report::Rates;
        extern Style = crate::worked_examples_rust::report::Style;
        extern Totals = crate::worked_examples_rust::report::Totals;
        extern Table = crate::worked_examples_rust::report::Table;
        extern Alerts = crate::worked_examples_rust::report::Alerts;
        extern summarize: fn ([Order; _], Rates) => Totals = crate::worked_examples_rust::report::summarize;
        extern render_table: fn (Totals, Style) => Table = crate::worked_examples_rust::report::render_table;
        extern find_alerts: fn (Totals) => Alerts = crate::worked_examples_rust::report::find_alerts;
        report: {
            orders: [Order; _], rates: Rates, style: Style,
            totals: (summarize: { inputs: [orders, rates] }).value,
            table:  (render_table: { inputs: [totals, style] }).value,
            alerts: (find_alerts: { inputs: [totals] }).value,
        };
        report.build.visible: true;
    }
}

#[test]
fn s18_2() {
    use report::{take, Order};
    use report_graph::*;
    let orders = vec![
        Order {
            amount: 20,
            comment: "a",
        },
        Order {
            amount: 30,
            comment: "b",
        },
    ];
    let mut g = Report::new(ReportInputs {
        orders: orders.clone().into(),
        rates: 1,
        style: "plain",
    });
    // `new` works nothing out; reading an output runs the Rust functions it needs, once
    assert_eq!(take(), [0, 0, 0], "`new` runs nothing");
    assert_eq!(g.table(), "plain:50");
    assert_eq!(take(), [1, 1, 0], "the table needs the totals, not the alerts");
    assert!(!*g.alerts());
    assert_eq!(take(), [0, 0, 1], "the totals are kept");
    assert_eq!((g.table().as_str(), *g.alerts()), ("plain:50", false));
    assert_eq!(take(), [0, 0, 0], "nothing is set: what was read is kept");
    g.set_style("bold");
    assert_eq!((g.table().as_str(), *g.alerts()), ("bold:50", false));
    assert_eq!(
        take(),
        [0, 1, 0],
        "a different style runs render_table only"
    );
    g.set_style("bold");
    assert_eq!((g.table().as_str(), *g.alerts()), ("bold:50", false));
    assert_eq!(take(), [0, 0, 0], "an equal style runs nothing");
    let mut more = orders.clone();
    more.push(Order {
        amount: 70,
        comment: "c",
    });
    g.set_orders(more);
    assert_eq!((g.table().as_str(), *g.alerts()), ("bold:120", true));
    assert_eq!(take(), [1, 1, 1], "different totals run everything");
    let mut same_total = orders.clone();
    same_total[0].amount = 90;
    same_total[1].comment = "edited";
    g.set_orders(same_total);
    assert_eq!((g.table().as_str(), *g.alerts()), ("bold:120", true));
    // what an input reaches is forgotten by the program's dependencies, not by the values
    // (OPEN_QUESTIONS 81): equal totals do not stop the change at summarize
    assert_eq!(take(), [1, 1, 1], "different orders run everything they reach");
}

mod units {
    graph::graph! {
        Length: id;
        Unit: { scale: Rational: > 0, dim: Length };
        Quantity: { value: F64, unit: Unit };
        km: Unit: { scale: 1000, dim: Length };
        m:  Unit: { scale: 1, dim: Length };
        to: { q: Quantity, u: Unit,
              from: q.unit,
              from.dim == u.dim: true,
              factor: from.scale / u.scale,
              value: Quantity: { value: q.value * factor, unit: u } };
        km_to_m: { d: F64, value: (to: { q: Quantity: { value: d, unit: km }, u: m }).value.value };
        km_to_m.build.visible: true;
    }
}

#[test]
fn s18_3() {
    let g = units::KmToM::new(units::KmToMInputs { d: 2.5 });
    assert_eq!(g.value(), 2500.0);
}

mod flows {
    graph::graph! {
        scale_both: { a: F64, b: F64, double: a * 2, triple: b * 3 };
        scale_both.build.visible: true;
    }
}

#[test]
fn s18_4() {
    let mut g = flows::ScaleBoth::new(flows::ScaleBothInputs { a: 1.0, b: 1.0 });
    let (double, triple) = (g.double(), g.triple());
    g.set_a(4.0);
    assert_eq!((g.double(), g.triple()), (8.0, 3.0));
    assert!(g.double() != double);
    assert!(g.triple() == triple);
}

mod numbers {
    pub mod sum {
        graph::graph! {
                f: { a: Int32, b: Int32, value: a + b };
            f.build.visible: true;
        }
    }
    pub mod narrowed {
        graph::graph! {
                f: { a: Int32, b: Int32, value: Int32: match a + b {
                    s: Int32 => s,
                    _         => 0,
                } };
            f.build.visible: true;
        }
    }
}

#[test]
fn s18_5() {
    let (a, b) = (i32::MAX, 1);
    // OPEN_QUESTIONS #11: the sum of two Int32s is an `Int`; today it is given an i64
    let v: i64 = numbers::sum::F::new(numbers::sum::FInputs { a, b }).value();
    assert_eq!(v, 2147483648);
    // was `check`: whether the sum fits is a `match`
    let v: i32 = numbers::narrowed::F::new(numbers::narrowed::FInputs { a, b }).value();
    assert_eq!(v, 0);
    let v: i32 = numbers::narrowed::F::new(numbers::narrowed::FInputs { a: 2, b: 3 }).value();
    assert_eq!(v, 5);
}

#[test]
#[ignore = "OPEN_QUESTIONS #1 (`wrap`'s `into`), and `floor` of a set of many exact numbers"]
fn s18_5_wrap_and_division() {
    for src in [
        "f: { a: Int32, b: Int32, value: (wrap: { n: a + b, into: Int32 }).value };",
        "f: { a: Int32, b: Int32, value: Int64: match b { 0 => 0, d => (a / d).floor } };",
        "f: { a: Int32, b: Int32, value: Int32: match b { d: > 0 => (a / d).floor, _ => 0 } };",
    ] {
        let code = expand(src);
        assert!(
            !code.contains("compile_error") && !code.contains("`f`: E-"),
            "{code}"
        );
    }
    // Run: wrap of i32::MAX + 1 is i32::MIN; i32::MIN / -1 is 2147483648 as an Int64;
    // 7 / 0 gives 0; -7 / 2 floored is -4 (the earlier `quot` gave -3).
}

mod grader {
    // (the struct is `grader`, as the earlier `export grade as Grader`: a struct `grade`
    // would be the Rust type `Grade`, the name of the set of tags)
    graph::graph! {
        Percent: Int32: >= 0: <= 100;
        High: id; Low: id;
        Grade: High | Low;
        grader: { p: Percent, value: Grade: match p >= 50 { true => High, _ => Low } };
        Grade.build.visible: true;
        grader.build.visible: true;
    }
}

#[test]
fn s18_6() {
    use grader::*;
    assert!(Percent::new(101).is_err());
    let mut g = Grader::new(GraderInputs { p: Percent::new(70).unwrap() });
    assert_eq!(g.value(), Grade::High);
    assert!(Percent::new(-1).is_err());
    g.set_p(Percent::new(10).unwrap());
    assert_eq!(g.value(), Grade::Low);
}
