//! Positions of a list given by Rust, counted from either end and `None` past them, `??`, and
//! fields taken apart inside braces, in the Rust `graph!` writes, with the same answers as the
//! evaluator gives for the same inputs known when compiling. The hand-written target is
//! `crates/graph-codegen/tests/targets/positions.rs`.

use crate::book_support as book_support;
use book_support::*;

const ENDS: &str = r#"
Ends: {
    ys:    [Int32; _],
    i:     Int32,
    n:     Int32 | None,
    first: ys[0] ?? 0,
    last:  ys[-1] ?? 0,
    back:  ys[-2] ?? 0,
    at:    ys[i] ?? -1,
    or_n:  n ?? 7,
};
"#;

mod ends {
    graph::graph! {
        Ends: {
            ys:    [Int32; _],
            i:     Int32,
            n:     Int32 | None,
            first: ys[0] ?? 0,
            last:  ys[-1] ?? 0,
            back:  ys[-2] ?? 0,
            at:    ys[i] ?? -1,
            or_n:  n ?? 7,
        };
        Ends.build.visible: true;
    }
}

mod step {
    graph::graph! {
        P: { n: Int32, { a: Int32, b: Int32 }: match n { 0 => { a: 1, b: 2 }, _ => { a: n, b: 7 } }, c: a + b };
        P.build.visible: true;
    }
}

fn evaluated(ys: &[i32], i: i32, n: Option<i32>, field: &str) -> String {
    let ys: Vec<String> = ys.iter().map(|y| y.to_string()).collect();
    let n = n.map_or("None".to_string(), |n| n.to_string());
    let src = format!("{ENDS}e: Ends: {{ ys: [{}], i: {i}, n: {n} }};\nv: e.{field};", ys.join(", "));
    value(&src, "v")
}

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    use super::*;

    #[test]
    #[ignore = "slow: the full tier"]
    fn the_evaluator_and_rust_agree_on_positions() {
        use ends::*;
        for ys in [&[][..], &[9][..], &[5, 6, 7][..]] {
            for i in [-4, -3, -1, 0, 1, 2, 3, i32::MIN, i32::MAX] {
                for n in [None, Some(3)] {
                    let g = Ends::new(EndsInputs { ys: ys.to_vec().into(), i, n });
                    for (field, got) in [
                        ("first", g.first()),
                        ("last", g.last()),
                        ("back", g.back()),
                        ("at", g.at()),
                        ("or_n", g.or_n()),
                    ] {
                        assert_eq!(got.to_string(), evaluated(ys, i, n, field), "{field} of {ys:?}, i {i}, n {n:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn the_evaluator_and_rust_agree_on_fields_taken_apart() {
    use step::*;
    let src = "P: { n: Int32, { a: Int32, b: Int32 }: match n { 0 => { a: 1, b: 2 }, _ => { a: n, b: 7 } }, c: a + b };\n";
    for n in [0, 1, -5] {
        let g = P::new(PInputs { n });
        for (field, got) in [("a", i64::from(g.a())), ("b", i64::from(g.b())), ("c", g.c())] {
            assert_eq!(got.to_string(), value(&format!("{src}v: (P: {{ n: {n} }}).{field};"), "v"), "{field} at {n}");
        }
    }
}
