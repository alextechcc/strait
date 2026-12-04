//! (codegen loop 6) Round 5's three struct programs (`crates/graph-codegen/tests/targets/`
//! `order.rs`, `port_parser.rs`, `trip.rs`) through `graph!`, and the evaluator giving the
//! same answers: `targets_compare` counts the generated lines, this compiles them and runs
//! them. The programs are the targets' `PROGRAM`s, copied to `tests/programs/` (a program
//! with `f"…"` is no Rust token stream, so `graph!` reads it with `include`; the trip, after
//! the units, is written here as tokens); the first test checks the copies are the targets'
//! programs.

use std::borrow::Cow;

mod order {
    graph::graph! { include "tests/programs/order.graph"; }
}

mod port_parser {
    graph::graph! { include "tests/programs/port_parser.graph"; }
}

// (the trip is read in the units' scope, as the target's program is written after them: the
// program's tokens after the `include`, `TRIP` the same text)
mod trip {
    graph::graph! {
        include "examples/units/units.graph";
        trip: {
            distance:  Kilometres: { amount: F64 },
            walk:      Metres: { amount: F64 },
            outside:   DegreesC: { amount: F64 },
            whole:     distance + walk,
            longer:    walk < distance,
            in_metres: (convert: { from: whole, to: metre }).value.amount,
            in_kelvin: (convert: { from: outside, to: kelvin }).value.amount,
        };
        trip.build.visible: true;
    }
}

const TRIP: &str = r#"trip: {
    distance:  Kilometres: { amount: F64 },
    walk:      Metres: { amount: F64 },
    outside:   DegreesC: { amount: F64 },
    whole:     distance + walk,
    longer:    walk < distance,
    in_metres: (convert: { from: whole, to: metre }).value.amount,
    in_kelvin: (convert: { from: outside, to: kelvin }).value.amount,
};
trip.build.visible: true;
"#;

fn program(name: &str) -> String {
    if name == "trip" {
        return TRIP.to_string();
    }
    let p = format!("{}/tests/programs/{name}.graph", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&p).expect(&p)
}

fn target_program(name: &str) -> String {
    let p = format!("{}/../graph-codegen/tests/targets/{name}.rs", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&p).expect(&p);
    let at = text.find("PROGRAM: &str = r").expect("a PROGRAM") + "PROGRAM: &str = r".len();
    let hashes = text[at..].chars().take_while(|&c| c == '#').count();
    let start = at + hashes + 1;
    let close = format!("\"{};", "#".repeat(hashes));
    let end = start + text[start..].find(&close).expect("its end");
    text[start..end].to_string()
}

fn evaluated(src: &str, path: &str) -> String {
    let p = graph_compiler::Source::text(src).evaluate().unwrap_or_else(|e| panic!("{e}\n{src}"));
    p.show(path).unwrap_or_else(|e| panic!("{path}: {e}\n{src}"))
}

#[test]
fn the_programs_are_the_targets() {
    for name in ["order", "port_parser", "trip"] {
        assert_eq!(program(name), target_program(name), "{name}");
    }
}

#[test]
fn order_agrees_with_the_evaluator() {
    use graph::graph_std::VecList;
    use order::*;
    let item = |n: &'static str, q| Item { name: Cow::Borrowed(n), qty: q };
    let cases: Vec<(i32, Option<&str>, Size, Shape, &[(&str, i32)], bool, Vec<(&'static str, i32)>)> = vec![
        (7, None, Size::Small, Shape::Circle(Circle { r: 2.5 }), &[("tea", 3), ("jam", 4)], false, vec![("tea", 2), ("bun", 5)]),
        (9, Some("leave at the door"), Size::Large, Shape::Square(Square { side: 1.5 }), &[("tea", 3)], true, vec![("tea", 1)]),
        (1, None, Size::Large, Shape::Circle(Circle { r: 1.0 }), &[], false, vec![]),
        (
            2147483647,
            None,
            Size::Small,
            Shape::Square(Square { side: 2.0 }),
            &[("tea", -2147483648)],
            true,
            vec![("tea", 2147483647); 4],
        ),
    ];
    for (number, note, size, shape, prices, rush, items) in cases {
        let prices_map: Prices = prices.iter().map(|(k, v)| (k.to_string(), *v)).collect();
        let g = Order::new(OrderInputs {
            number: Number::new(number).unwrap(),
            code: Code::new("ABC".into()).unwrap(),
            note: note.map(str::to_string),
            size,
            shape,
            prices: prices_map,
            rush,
            items: Items::new(VecList::from_vec(items.iter().map(|(n, q)| item(n, *q)).collect())).unwrap(),
        });
        let facts = format!(
            "number: {number};\ncode: \"ABC\";\nnote: {};\nsize: {};\nshape: {};\nprices: {{ {} }};\nrush: {rush};\nitems: [{}];\n",
            note.map_or("None".to_string(), |n| format!("{n:?}")),
            match size {
                Size::Small => "Small",
                Size::Large => "Large",
            },
            match shape {
                Shape::Circle(c) => format!("Circle: {{ r: {} }}", graph::graph_std::text::repr_f64(c.r)),
                Shape::Square(s) => format!("Square: {{ side: {} }}", graph::graph_std::text::repr_f64(s.side)),
            },
            prices.iter().map(|(k, v)| format!("self[{k:?}]: {v}")).collect::<Vec<_>>().join(", "),
            items.iter().map(|(n, q)| format!("{{ name: {n:?}, qty: {q} }}")).collect::<Vec<_>>().join(", "),
        );
        let src = format!("{}{facts}", program("order"));
        let rust = [
            ("count", g.count().to_string()),
            ("label", format!("{:?}", g.label())),
            ("pieces", g.pieces().to_string()),
            ("cost", g.cost().to_string()),
            ("area", graph::graph_std::text::repr_f64(g.area())),
            ("post", format!("{:?}", g.post())),
            ("slip", format!("{:?}", g.slip())),
        ];
        for (field, r) in rust {
            assert_eq!(r, evaluated(&src, &format!("Order.{field}")), "{field}\n{facts}");
        }
    }
}

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    use super::*;

    #[test]
    #[ignore = "slow: the full tier"]
    fn port_parser_agrees_with_the_evaluator() {
        use port_parser::*;
        let shown = |r: &PortParserResult| match r {
            PortParserResult::UInt16(p) => p.to_string(),
            PortParserResult::EmptyInput(e) => format!("{{ expected: {:?}, kind: {:?} }}", e.expected, EmptyInput::KIND),
            PortParserResult::NotInteger(e) => format!("{{ kind: {:?}, text: {:?} }}", NotInteger::KIND, e.text),
            PortParserResult::OutOfRange(e) => format!(
                "{{ kind: {:?}, maximum: {}, minimum: {}, number: {} }}",
                OutOfRange::KIND,
                OutOfRange::MAXIMUM,
                OutOfRange::MINIMUM,
                e.number
            ),
        };
        let mut g = PortParser::new(PortParserInputs::default());
        for text in ["8080", "", "hello", "70000", "-1", "0", "65535", "65536", "+80", "1.5", "-9223372036854775808"] {
            g.set_port_text(text);
            let src = format!("{}port_text: {text:?};\n", program("port_parser"));
            assert_eq!(shown(g.result()), evaluated(&src, "PortParser.result"), "{text:?}");
        }
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn trip_agrees_with_the_evaluator() {
        use trip::*;
        let units = std::fs::read_to_string(format!("{}/examples/units/units.graph", env!("CARGO_MANIFEST_DIR"))).unwrap();
        for (d, w, o) in [(12.5, 500.0, 21.0), (0.25, 300.0, -40.0), (-0.0, -0.0, -0.0), (0.1, 0.2, 0.3)] {
            let g = Trip::new(TripInputs { distance_amount: d, walk_amount: w, outside_amount: o });
            let f = graph::graph_std::text::repr_f64;
            // (a negative number written as the negation of one)
            let written = |x: f64| if x.is_sign_negative() { format!("-({})", f(-x)) } else { f(x) };
            let facts = format!(
                "trip: {{ distance: {{ amount: {} }}, walk: {{ amount: {} }}, outside: {{ amount: {} }} }};\n",
                written(d),
                written(w),
                written(o)
            );
            let src = format!("{units}\n{}{facts}", program("trip"));
            assert_eq!(f(g.whole().amount), evaluated(&src, "trip.whole.amount"), "{facts}");
            assert_eq!(g.longer().to_string(), evaluated(&src, "trip.longer"), "{facts}");
            assert_eq!(f(g.in_metres()), evaluated(&src, "trip.in_metres"), "{facts}");
            assert_eq!(f(g.in_kelvin()), evaluated(&src, "trip.in_kelvin"), "{facts}");
        }
    }
}
