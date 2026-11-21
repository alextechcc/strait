//! Ports, failures, templates and generic structs beyond the worked examples.

mod counter {
    graph::graph! {
        main: {
            clicks: { of: Int32, ..Events }.is,
            step: Int32,
            count: { of: [Int64, 0], ..Kept }.is,
            next: { count: { of: [Int64, count + { of: clicks, ..len }.is * step], ..wrap }.is },
            big: next.count > 5,
        };
        export main as Counter;
    }
    #[test]
    fn events_and_kept_state() {
        let mut g = Counter::new(CounterInputs { step: 2 });
        assert_eq!(*g.count(), 0);
        g.push_clicks(1);
        g.push_clicks(1);
        assert_eq!(*g.settle().count(), 4);
        assert_eq!(*g.count(), 4);
        // the batch is consumed: the next snapshot has no events, and the state is kept
        assert!(g.is_stale());
        let s = g.settle();
        assert_eq!(*s.count(), 4);
        assert!(!*s.big());
        assert!(!g.is_stale());
        g.push_clicks(7);
        assert!(*g.settle().big());
        assert_eq!(*g.count(), 6);
    }
}

mod source {
    use graph::Sourced;
    graph::graph! {
        view: { http: { of: [Str, Int32], ..Source }.is, page: Str,
                is: match ({ of: page, ..http }.is) { Pending => -1, n => n * 2 } };
        raw: { http: { of: [Str, Int32], ..Source }.is, page: Str, is: { of: page, ..http }.is };
        export view as View;
        export raw as Raw;
    }
    #[test]
    fn reading_the_world() {
        let mut g = View::new(ViewInputs { page: "a".to_string() });
        assert_eq!(*g.settle().is(), -1);
        assert_eq!(g.demands_http().collect::<Vec<_>>(), [&"a".to_string()]);
        g.provide_http("b", 5);
        assert!(!g.settle().is_changed(), "a key nobody reads wakes nothing");
        g.provide_http("a", 21);
        assert_eq!(*g.settle().is(), 42);
        g.set_page("b");
        assert_eq!(*g.settle().is(), 10);
        assert_eq!(g.demands_http().collect::<Vec<_>>(), [&"b".to_string()]);
        g.retract_http(&"b".to_string());
        assert_eq!(*g.settle().is(), -1);
        let mut r = Raw::new(RawInputs { page: "x".to_string() });
        assert_eq!(*r.settle().is(), Sourced::Pending);
        r.provide_http("x", 3);
        assert_eq!(*r.settle().is(), Sourced::Ready(3));
    }
}

mod failures {
    graph::graph! {
        #[failure] tag TooBig;
        limit: { x: Int32, is: match x > 100 { true => TooBig, false => x } };
        // a failure is a value: whoever uses it matches, and passes it up by saying so
        add_limited: { a: Int32, b: Int32, is: match ({ x: a, ..limit }.is) {
            TooBig => TooBig,
            la => match ({ x: b, ..limit }.is) { TooBig => TooBig, lb => la + lb },
        } };
        export add_limited as AddLimited;
    }
    #[test]
    fn a_match_passes_failures_up() {
        let mut g = AddLimited::new(AddLimitedInputs { a: 1, b: 2 });
        let v: Result<i64, TooBig> = g.settle().is().clone();
        assert_eq!(v, Ok(3));
        g.set_b(500);
        assert_eq!(*g.settle().is(), Err(TooBig));
        g.set_a(500);
        g.set_b(1);
        assert_eq!(*g.settle().is(), Err(TooBig));
    }
}

mod templates {
    use graph::Vector;
    graph::graph! {
        stats: { xs: [..Int32], k: Int32,
            scaled: { of: [xs, { x: _, is: { of: [Int32, x * k], ..wrap }.is }], ..map }.is,
            big: { of: [scaled, { x: _, is: x > 10 }], ..filter }.is,
            // the first value of a fold over a list not yet known must itself be not yet
            // known, or what is carried is taken to be exactly that value
            zero: { of: [Int64, k * 0], ..wrap }.is,
            total: { of: [big, zero, { acc: _, x: _, is: { of: [Int64, acc + x], ..wrap }.is }], ..fold }.is,
            count: { of: big, ..len }.is,
        };
        export stats as Stats;
    }
    #[test]
    fn collections() {
        let mut g = Stats::new(StatsInputs { xs: vec![1, 5, 20].into(), k: 3 });
        {
            let s = g.settle();
            assert_eq!(s.scaled().to_vec(), [3, 15, 60]);
            assert_eq!(*s.total(), 75);
            assert_eq!(*s.count(), 2);
        }
        let before = g.template_evaluations();
        let xs: Vector<i32> = vec![1, 5, 20, 4].into();
        g.set_xs(xs);
        assert_eq!(*g.settle().total(), 87);
        // only the new element is mapped and tested; the fold extends by one step
        assert_eq!(g.template_evaluations() - before, 3);
    }
}

mod options {
    graph::graph! {
        succ: { o: { of: Int32, ..Optional }.is, is: match o { { of: v, ..Some } => v + 1, _ => 0 } };
        export succ as Succ;
    }
    #[test]
    fn options() {
        let mut g = Succ::new(SuccInputs { o: Some(4) });
        assert_eq!(*g.settle().is(), 5);
        g.set_o(None);
        assert_eq!(*g.settle().is(), 0);
    }
}

#[test]
fn s18_3_generated_code_is_one_multiplication() {
    let src = "Unit: { scale: NonZero, dim: Keyword };
        Quantity: { value: Float64, unit: Unit };
        km: { scale: 1000, dim: .length, ..Unit };
        m: { scale: 1, dim: .length, ..Unit };
        to: { q: _, u: _,
              from: q.unit,
              from.dim == u.dim: true,
              factor: from.scale / u.scale,
              is: { value: q.value * factor, unit: { scale: u.scale, dim: u.dim, ..Unit }, ..Quantity } };
        km_to_m: { d: Float64, is: { q: { value: d, unit: km, ..Quantity }, u: m, ..to }.is.value };
        export km_to_m as KmToM;";
    let out = graph_codegen::expand(src.parse().unwrap(), None).to_string();
    assert!(out.contains("self . p_d . clone () * 1000f64"), "{out}");
    // everything up to the navigation anchors is what runs
    let code = &out[..out.find("fn __graph_navigation").unwrap()];
    assert!(!code.contains("Quantity") && !code.contains("Unit"), "no unit, tag or map remains");
    assert_eq!(code.matches(" * ").count(), 1);
}

#[test]
fn errors_reach_the_user_as_compile_errors() {
    let out = graph_codegen::expand("f: { a: Int32, b: Int32, is: Int32, is: a + b }; export f as F;".parse().unwrap(), None).to_string();
    assert!(out.contains("compile_error") && out.contains("E-UNPROVEN"), "{out}");
    let out = graph_codegen::expand("f: { x: Int32, is: x * x * x * x * x }; export f as F;".parse().unwrap(), None).to_string();
    assert!(out.contains("E-UNBOUNDED"), "{out}");
}

mod collections {
    use graph::{Graph, Map};
    graph::graph! {
        summary: { prices: { of: [Str, Int32], ..Map }.is, n: UInt8, extra: Str,
            doubled: { of: [prices, { p: _, is: { of: [Int32, p * 2], ..wrap }.is }], ..map_values }.is,
            zero: { of: [Int64, n * 0], ..wrap }.is,
            total: { of: [doubled, zero, { acc: _, k: _, v: _, is: { of: [Int64, acc + v], ..wrap }.is }], ..fold_entries }.is,
            idx: { of: n, ..range }.is,
            names: { of: prices, ..keys }.is,
            firsts: match ({ of: idx, ..len }.is) < 2 { true => idx, false => { of: [idx, 0, 2], ..slice }.is },
            without: { of: { of: [prices, extra], ..dissoc }.is, ..len }.is,
            found: { of: [prices, extra], ..get }.is,
        };
        export summary as Summary;
    }
    #[test]
    fn run_time_maps_and_ranges() {
        let prices: Map<String, i32> = [("a".to_string(), 1), ("b".to_string(), 5)].into_iter().collect();
        let out = Summary::eval(SummaryInputs { prices, n: 5, extra: "b".to_string() }).unwrap();
        assert_eq!(out.total, 12);
        assert_eq!(out.names.to_vec(), ["a", "b"]);
        assert_eq!(out.firsts.to_vec(), [0, 1]);
        assert_eq!(out.without, 1);
        assert_eq!(out.found, Ok(5));
        let prices: Map<String, i32> = Map::new();
        let out = Summary::eval(SummaryInputs { prices, n: 0, extra: "zz".to_string() }).unwrap();
        assert_eq!(out.found, Err(graph::Missing { key: "zz".to_string() }));
    }
}

mod tested_events {
    graph::graph! {
        Level: Int32 & >= 0;
        sum: { levels: { of: Level, ..Events }.is, is: { of: levels, ..list.sum }.is };
        export sum as Sum;
    }
    #[test]
    fn events_are_tested_at_the_door() {
        let mut g = Sum::new(SumInputs {});
        assert!(g.push_levels(-1).is_err());
        g.push_levels(4).unwrap();
        g.push_levels(5).unwrap();
        assert_eq!(*g.settle().is(), 9);
    }
}

mod generic {
    use graph::Graph;
    #[allow(unused_imports)]
    use graph::Map;
    graph::graph! {
        area: { a: Float64, b: Float64, is: a * b };
        export area as Area;
    }
    /// Any graph can be driven through the trait.
    fn once<G: Graph>(inputs: G::Inputs) -> G::Outputs
    where
        G::InputError: std::fmt::Debug,
        G::Trap: std::fmt::Debug,
    {
        G::eval(inputs).unwrap()
    }
    #[test]
    fn graphs_implement_a_trait() {
        assert_eq!(once::<Area>(AreaInputs { a: 2.0, b: 3.0 }).is, 6.0);
        // this graph cannot trap and its inputs cannot be refused: no Result anywhere
        let mut g = Area::new(AreaInputs { a: 1.0, b: 1.0 });
        let v: f64 = *g.settle().is();
        assert_eq!(v, 1.0);
    }
}

mod structs_in_structs {
    graph::graph! {
        sum: { a: Int32, b: Int32, is: { of: [Int32, a + b], ..wrap }.is };
        twice: { a: Int32, b: Int32, s: { a: a, b: b, ..sum }.is, is: { of: [Int32, s * 2], ..wrap }.is };
        export twice as Twice;
    }
    #[test]
    fn a_struct_is_used_inside_another_at_run_time() {
        assert_eq!(*Twice::new(TwiceInputs { a: 1, b: 2 }).settle().is(), 6);
    }
}

mod vectors {
    use graph::Graph;
    graph::graph! {
        Level: Int32 & >= 0;
        // an arm that is a set of lists tests every member; the rest of a list can be named
        tail_levels: { xs: [..Int32], is: match xs {
            [] => -1,
            [first, ..rest] => match rest { ok & [..Level] => { of: ok, ..len }.is + first, _ => -2 },
        } };
        export tail_levels as TailLevels;

        // an input whose members are of a narrower set is tested at the door, member by member
        count: { ls: [..Level], is: { of: ls, ..len }.is };
        export count as Count;

        // lengths are related: map keeps them, push adds one
        ends: { xs: [..Int32],
            ys: { of: [xs, { x: _, is: { of: [Int32, x + 1], ..wrap }.is }], ..map }.is,
            zs: { of: [ys, 0], ..push }.is,
            is: match ({ of: xs, ..len }.is) > 0 { true => ys.0 + zs.1, false => 0 },
        };
        export ends as Ends;
    }
    #[test]
    fn rest_patterns_and_element_tests() {
        let run = |v: Vec<i32>| TailLevels::eval(TailLevelsInputs { xs: v.into() }).unwrap().is;
        assert_eq!(run(vec![]), -1);
        assert_eq!(run(vec![10, 1, 2, 3]), 13);
        assert_eq!(run(vec![10, 1, -2, 3]), -2);
        assert!(Count::new(CountInputs { ls: vec![1, -1].into() }).is_err());
        assert_eq!(*Count::new(CountInputs { ls: vec![1, 2].into() }).unwrap().settle().is(), 2);
        assert_eq!(Ends::eval(EndsInputs { xs: vec![5, 6].into() }).unwrap().is, 13);
        assert_eq!(Ends::eval(EndsInputs { xs: vec![5].into() }).unwrap().is, 6);
    }
}

mod sources_in_templates {
    use graph::{Graph, Sourced};
    graph::graph! {
        Price: Int32 & >= 0;
        // one read per member: the struct `map` is given reads the source itself
        basket: { prices: { of: [Str, Price], ..Source }.is, skus: [..Str],
            each: { of: [skus, { sku: _, is: match ({ of: sku, ..prices }.is) { Pending => 0, p => p } }], ..map }.is,
            is: { of: each, ..list.sum }.is,
        };
        export basket as Basket;
    }
    #[test]
    fn a_mapped_function_reads_a_source() {
        let mut g = Basket::new(BasketInputs { skus: vec!["a".to_string(), "b".to_string()].into() });
        assert_eq!(*g.settle().is(), 0);
        let mut want: Vec<_> = g.demands_prices().cloned().collect();
        want.sort();
        assert_eq!(want, ["a", "b"]);
        assert!(g.provide_prices("a", -5).is_err(), "provided values are tested at the door");
        g.provide_prices("a", 5).unwrap();
        g.provide_prices("b", 7).unwrap();
        assert_eq!(*g.settle().is(), 12);
        g.retract_prices(&"a".to_string());
        assert_eq!(*g.settle().is(), 7);
        let _ = Sourced::<i32>::Pending;
        assert!(!Graph::needs_settle(&g));
    }
}

mod rust_functions_and_types {
    pub fn first_n(n: i32) -> graph::Vector<i32> {
        (0..n).collect()
    }
    graph::graph! {
        extern first_n: fn (Int32) => [..Int32];
        count: { k: Int32, is: { of: { of: k, ..first_n }.is, ..len }.is };
        export count as Count;
        B: { a: A };
        A: { v: Int32 };  // declared after its use
        inner: { b: B, is: b.a.v };
        export inner as Inner;
    }
    #[test]
    fn rust_functions_are_used_and_types_come_in_any_order() {
        use graph::Graph;
        assert_eq!(Count::eval(CountInputs { k: 4 }).unwrap().is, 4);
        assert_eq!(Inner::eval(InnerInputs { b: B { a: A { v: 9 } } }).unwrap().is, 9);
    }
}

mod generic_definitions {
    graph::graph! {
        // `f` and `x` may be anything: what is done with them is checked where `twice` is used
        twice: { f: _, x: _, is: { y: { y: x, ..f }.is, ..f }.is };
        bump: { n: Int32, is: { f: { y: Int32, is: match y < 100 { true => y + 1, false => y } }, x: n, ..twice }.is };
        export bump as Bump;
    }
    #[test]
    fn structs_over_structs() {
        use graph::Graph;
        assert_eq!(Bump::eval(BumpInputs { n: 5 }).unwrap().is, 7);
    }
}

#[test]
fn a_match_must_cover_every_value() {
    let out = graph_codegen::expand("f: { o: { of: Int32, ..Optional }.is, is: match o { { of: v, ..Some } => v } }; export f as F;".parse().unwrap(), None).to_string();
    assert!(out.contains("E-NONEXHAUSTIVE"), "{out}");
}

mod formatting {
    graph::graph! {
        // everything known: the text is a constant
        known: { of: ["{}-{:>4}|{:.3}|{{{1}}}|{:+05}", "a", 12, 5 / 18, 7], ..format }.is;
        export known;

        // known inputs are folded into the text; the others are formatted when settling
        report: { name: Str, n: Int32, x: Float64, ok: Bool,
            line: { of: ["{} has {:03} items at {:.2} ({}), {}", name, n, x, "each", ok], ..format }.is,
            plain: { of: ["{} {}", x, 1.5], ..format }.is,
            again: { of: ["{0}{0}", n], ..format }.is,
        };
        export report as Report;
    }

    #[test]
    fn format_is_a_library_entry() {
        assert_eq!(KNOWN, format!("{}-{:>4}|0.278|{{{1}}}|{:+05}", "a", 12, 7));
        let mut g = Report::new(ReportInputs { name: "box".into(), n: 7, x: 2.0, ok: true });
        let s = g.settle();
        assert_eq!(s.line(), "box has 007 items at 2.00 (each), true");
        assert_eq!(s.plain(), "2 1.5");
        assert_eq!(s.again(), "77");
    }

    #[test]
    fn a_wrong_format_does_not_build() {
        let bad = |src: &str| {
            let out = graph_codegen::expand(src.parse().unwrap(), None).to_string();
            assert!(out.contains("E-FORMAT"), "{src}: {out}");
        };
        bad("t: { of: [\"{} {}\", 1], ..format }.is; export t;");
        bad("t: { of: [\"{}\", 1, 2], ..format }.is; export t;");
        bad("t: { of: [\"{:x}\", 1], ..format }.is; export t;");
        bad("t: { of: [\"{}\", 1 / 3], ..format }.is; export t;");
        bad("f: { s: Str, is: { of: [s, 1], ..format }.is }; export f as F;");
        bad("f: { v: [..Int32], is: { of: [\"{}\", v], ..format }.is }; export f as F;");
    }
}

/// Editors resolve a name through the identifier in the expansion that carries its span,
/// so what is generated must be spanned at the source that declares or uses it.
#[test]
fn generated_names_point_into_the_source() {
    use proc_macro2::{TokenStream, TokenTree};
    fn lines(ts: TokenStream, name: &str, out: &mut Vec<usize>) {
        for t in ts {
            match t {
                TokenTree::Group(g) => lines(g.stream(), name, out),
                TokenTree::Ident(i) if i == name => out.push(i.span().start().line),
                _ => {}
            }
        }
    }
    let src = "P: { alpha: Int32, beta: Int32 };\nf: { p: P, twice: { of: [Int32, p.alpha * 2], ..wrap }.is };\nexport f\n as F;";
    let out = graph_codegen::expand(src.parse().unwrap(), None);
    let at = |name: &str| {
        let mut v = Vec::new();
        lines(out.clone(), name, &mut v);
        v.sort();
        v.dedup();
        v
    };
    assert_eq!(at("alpha"), [1], "the field at its declaration");
    assert_eq!(at("twice"), [2], "an output at the key that names it");
    assert_eq!(at("settle"), [4], "methods at the export");
    assert_eq!(at("set_p"), [2], "a setter at its input");
    assert_eq!(at("i32").iter().filter(|l| **l == 1).count(), 1, "a prelude type shows its Rust type where it is used");
}
