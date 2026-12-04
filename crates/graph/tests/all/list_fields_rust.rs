//! The fields of a list given later that the generated Rust works out with what a `Vec` and a
//! slice have (a sum, a sort, `iter().rev()`, `enumerate`, a window of two, a set of the members
//! seen, `first`, the length of the slice after it): each is `List`'s written definition (`lists.graph`), whose
//! set the evaluator works out over the list as the set it is in, and whose step as the program
//! runs is the store's. Rust and the evaluator agree on lists of several lengths, repeats and
//! the extremes of `Int32` among them.
//!
//! (`xs.rest` itself as an output, a walk of it and its `sum` are not here: their Rust does not
//! build, before this change as after; TODO, "Lists given later". Floats are not here: the written `sum` adds from the right, `first + rest.sum`, and Rust's
//! `iter().sum()` from the left; TODO, "Lists given later".)

mod fields {
    graph::graph! {
        Fields: { xs: [Int32; _],
            total: xs.sum, order: xs.sorted, back: xs.reversed,
            numbered: xs.enumerated, neighbours: xs.pairs, unique: xs.is_unique,
            head: xs.first or 0, rest_len: xs.rest.len };
        Fields.build.visible: true;
    }
}
use fields::*;

const FIELDS: &str = "Fields: { xs: [Int32; _],
    total: xs.sum, order: xs.sorted, back: xs.reversed,
    numbered: xs.enumerated, neighbours: xs.pairs, unique: xs.is_unique,
    head: xs.first or 0, rest_len: xs.rest.len };";

/// What the evaluator says of `field` of `Fields` given the list `xs`, as the language writes
/// it.
fn evaluated(xs: &str, field: &str) -> String {
    let src = format!("{FIELDS}\nf: Fields: {{ xs: {xs} }};\nr: f.{field};");
    let p = graph_compiler::Source::text(&src).evaluate().unwrap_or_else(|e| panic!("{src}: {e}"));
    p.show("r").unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn written<T: std::fmt::Display>(xs: &[T]) -> String {
    format!("[{}]", xs.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "))
}

fn pairs<A: std::fmt::Display, B: std::fmt::Display>(xs: &[(A, B)]) -> String {
    format!("[{}]", xs.iter().map(|(a, b)| format!("[{a}, {b}]")).collect::<Vec<_>>().join(", "))
}

#[test]
fn rust_and_the_evaluator_agree_on_the_fields_of_a_list_given_later() {
    for xs in [
        vec![],
        vec![5],
        vec![5, 5],
        vec![3, -1, 7, 0],
        vec![2, 9, 2, -4, 9, 1],
        vec![i32::MIN, 2, i32::MAX, -9, 4, i32::MAX],
    ] {
        let lit = written(&xs);
        let f = Fields::new(FieldsInputs { xs: xs.clone().into() });
        assert_eq!(f.total().to_string(), evaluated(&lit, "total"), "sum of {lit}");
        assert_eq!(written(f.order().as_slice()), evaluated(&lit, "order"), "sorted of {lit}");
        assert_eq!(written(f.back().as_slice()), evaluated(&lit, "back"), "reversed of {lit}");
        assert_eq!(pairs(f.numbered().as_slice()), evaluated(&lit, "numbered"), "enumerated of {lit}");
        assert_eq!(pairs(f.neighbours().as_slice()), evaluated(&lit, "neighbours"), "pairs of {lit}");
        assert_eq!(f.unique().to_string(), evaluated(&lit, "unique"), "is_unique of {lit}");
        assert_eq!(f.head().to_string(), evaluated(&lit, "head"), "first of {lit}");
        assert_eq!(f.rest_len().to_string(), evaluated(&lit, "rest_len"), "len of the rest of {lit}");
    }
}
