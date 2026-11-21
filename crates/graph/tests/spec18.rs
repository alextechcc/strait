//! Run-time conformance: the worked examples of specification section 18.
use graph::graph;
use std::cell::Cell;

mod fib {
    use graph::graph;
    graph! {
        fib: { n: Int32, is: Int,
               is: match n < 2 { true => n, false => { n: n - 1, ..fib }.is + { n: n - 2, ..fib }.is } };
        k: { n: 30, ..fib }.is;
        export k;
    }
    #[test]
    fn s18_1() {
        let k: i32 = K;
        assert_eq!(k, 832040);
    }
}

mod report {
    use super::*;
    use graph::Vector;

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct Order { pub amount: i64, pub comment: &'static str }
    pub type Rates = i64;
    pub type Style = &'static str;
    pub type Totals = i64;
    pub type Table = String;
    pub type Alerts = bool;

    thread_local! {
        static RUNS: Cell<[u32; 3]> = const { Cell::new([0; 3]) };
    }
    fn bump(i: usize) { RUNS.with(|r| { let mut v = r.get(); v[i] += 1; r.set(v); }) }
    fn take() -> [u32; 3] { RUNS.with(|r| r.replace([0; 3])) }

    fn summarize(orders: &Vector<Order>, rates: &Rates) -> Totals { bump(0); orders.iter().map(|o| o.amount).sum::<i64>() * rates }
    fn render_table(t: &Totals, s: &Style) -> Table { bump(1); format!("{s}:{t}") }
    fn find_alerts(t: &Totals) -> Alerts { bump(2); *t > 100 }

    graph! {
        extern type Order; extern type Rates; extern type Style;
        extern type Totals; extern type Table; extern type Alerts;
        extern summarize: fn ([..Order], Rates) => Totals;
        extern render_table: fn (Totals, Style) => Table;
        extern find_alerts: fn Totals => Alerts;
        report: {
            orders: [..Order], rates: Rates, style: Style,
            totals: { of: [orders, rates], ..summarize }.is,
            table:  { of: [totals, style], ..render_table }.is,
            alerts: { of: totals, ..find_alerts }.is,
        };
        export report as Report;
    }

    #[test]
    fn s18_2() {
        let orders = vec![Order { amount: 20, comment: "a" }, Order { amount: 30, comment: "b" }];
        let mut g = Report::new(ReportInputs { orders: orders.clone().into(), rates: 1, style: "plain" });
        assert!(g.is_stale());
        {
            let s = g.settle();
            assert_eq!(s.table(), "plain:50");
            assert!(!*s.alerts());
            assert!(s.table_changed() && s.alerts_changed());
        }
        assert_eq!(take(), [1, 1, 1]);
        assert!(!g.is_stale());
        g.settle();
        assert_eq!(take(), [0, 0, 0], "nothing is set");
        g.set_style("bold");
        {
            let s = g.settle();
            assert_eq!(s.table(), "bold:50");
            assert!(s.table_changed() && !s.alerts_changed());
        }
        assert_eq!(take(), [0, 1, 0], "a different style runs render_table only");
        g.set_style("bold");
        g.settle();
        assert_eq!(take(), [0, 0, 0], "an equal style runs nothing");
        let mut more = orders.clone();
        more.push(Order { amount: 70, comment: "c" });
        g.set_orders(more);
        assert!(*g.settle().alerts());
        assert_eq!(take(), [1, 1, 1], "different totals run everything");
        let mut same_total = orders.clone();
        same_total[0].amount = 90;
        same_total[1].comment = "edited";
        g.set_orders(same_total);
        g.settle();
        assert_eq!(take(), [1, 0, 0], "equal totals stop the change at summarize");
    }
}

mod units {
    use graph::graph;
    graph! {
        Unit: { scale: NonZero, dim: Keyword };
        Quantity: { value: Float64, unit: Unit };
        km: { scale: 1000, dim: .length, ..Unit };
        m: { scale: 1, dim: .length, ..Unit };
        to: { q: _, u: _,
              from: q.unit,
              from.dim == u.dim: true,
              factor: from.scale / u.scale,
              is: { value: q.value * factor, unit: { scale: u.scale, dim: u.dim, ..Unit }, ..Quantity } };
        km_to_m: { d: Float64, is: { q: { value: d, unit: km, ..Quantity }, u: m, ..to }.is.value };
        export km_to_m as KmToM;
    }
    #[test]
    fn s18_3() {
        let mut g = KmToM::new(KmToMInputs { d: 2.5 });
        assert_eq!(*g.settle().is(), 2500.0);
    }
}

mod flows {
    use graph::graph;
    graph! {
        scale_both: { a: Float64, b: Float64, double: a * 2, triple: b * 3 };
        export scale_both as ScaleBoth;
    }
    #[test]
    fn s18_4() {
        let mut g = ScaleBoth::new(ScaleBothInputs { a: 1.0, b: 1.0 });
        g.settle();
        g.set_a(4.0);
        let s = g.settle();
        assert_eq!((*s.double(), *s.triple()), (8.0, 3.0));
        assert!(s.double_changed());
        assert!(!s.triple_changed());
    }
}

mod numbers {
    use graph::{graph, Mismatch};
    mod sum { graph::graph! {
    f: { a: Int32, b: Int32, is: a + b }; export f as F;
} }
    mod chk { graph::graph! {
    f: { a: Int32, b: Int32, is: { of: [Int32, a + b], ..check }.is }; export f as F;
} }
    mod wrp { graph::graph! {
    f: { a: Int32, b: Int32, is: { of: [Int32, a + b], ..wrap }.is }; export f as F;
} }
    mod q1 { graph::graph! {
    f: { a: Int32, b: Int32, is: match b != 0 { true => { of: [a, b], ..quot }.is, false => 0 } }; export f as F;
} }
    mod q2 { graph::graph! {
    f: { a: Int32, b: Int32, is: match b > 0 { true => { of: [a, b], ..quot }.is, false => 0 } }; export f as F;
} }
    graph! {
    unused: 0;
}

    #[test]
    fn s18_5() {
        let (a, b) = (i32::MAX, 1);
        let v: i64 = *sum::F::new(sum::FInputs { a, b }).settle().is();
        assert_eq!(v, 2147483648);
        let v: Result<i32, Mismatch> = *chk::F::new(chk::FInputs { a, b }).settle().is();
        assert!(v.is_err());
        let v: Result<i32, Mismatch> = *chk::F::new(chk::FInputs { a: 2, b: 3 }).settle().is();
        assert_eq!(v, Ok(5));
        let v: i32 = *wrp::F::new(wrp::FInputs { a, b }).settle().is();
        assert_eq!(v, i32::MIN);
        let v: i64 = *q1::F::new(q1::FInputs { a: i32::MIN, b: -1 }).settle().is();
        assert_eq!(v, 2147483648);
        let v: i64 = *q1::F::new(q1::FInputs { a: 7, b: 0 }).settle().is();
        assert_eq!(v, 0);
        let v: i32 = *q2::F::new(q2::FInputs { a: -7, b: 2 }).settle().is();
        assert_eq!(v, -3);
    }
}

mod grader {
    use graph::graph;
    graph! {
        Percent: Int & >= 0 & <= 100;
        tag High; tag Low;
        Grade: High | Low;
        grade: { p: Percent, is: Grade, is: match p >= 50 { true => High, false => Low } };
        export grade as Grader;
    }
    #[test]
    fn s18_6() {
        assert!(Grader::new(GraderInputs { p: 101 }).is_err());
        let mut g = Grader::new(GraderInputs { p: 70 }).unwrap();
        assert_eq!(*g.settle().is(), Grade::High(High));
        assert!(g.set_p(-1).is_err());
        g.set_p(10).unwrap();
        assert_eq!(*g.settle().is(), Grade::Low(Low));
    }
}
