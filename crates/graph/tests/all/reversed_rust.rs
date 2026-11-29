//! A list given by Rust, last to first (the library's `reversed`, written in the prelude as
//! position `len - 1 - i`; target `crates/graph-codegen/tests/targets/reversed.rs`): in Rust
//! the list walked from its end, `iter().rev()`. Rust and the evaluator agree on lists of
//! several lengths, for the list reversed, a walk of it and its length.

mod back {
    graph::graph! {
        Back: { xs: [Int32; _], back: xs.reversed, up: [x for x: > 0 in xs.reversed], n: back.len };
        Back.build.visible: true;
    }
}
use back::*;

/// What the evaluator says of `field` of `Back` given the list `xs`, as the language writes it.
fn evaluated(xs: &str, field: &str) -> String {
    let src = format!(
        "Back: {{ xs: [Int32; _], back: xs.reversed, up: [x for x: > 0 in xs.reversed], n: back.len }};\nb: Back: {{ xs: {xs} }};\nr: b.{field};"
    );
    let p = graph_compiler::Source::text(&src).evaluate().unwrap_or_else(|e| panic!("{src}: {e}"));
    p.show("r").unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn written(xs: &[i32]) -> String {
    format!("[{}]", xs.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "))
}

#[test]
fn rust_and_the_evaluator_agree_last_to_first() {
    for xs in [vec![], vec![5], vec![3, -1, 7, 0], vec![i32::MIN, 2, i32::MAX, -9, 4]] {
        let lit = written(&xs);
        let b = Back::new(BackInputs { xs: xs.clone().into() });
        assert_eq!(written(b.back().as_slice()), evaluated(&lit, "back"), "{lit}");
        assert_eq!(written(b.up().as_slice()), evaluated(&lit, "up"), "{lit}");
        assert_eq!(b.n().to_string(), evaluated(&lit, "n"), "{lit}");
        let mut want = xs.clone();
        want.reverse();
        assert_eq!(b.back().as_slice(), want.as_slice(), "{lit}");
    }
}
