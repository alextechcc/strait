//! The fields of a list given later that the generated Rust works out with what a `Vec` and a
//! slice have (a sum, a product, a sort, `iter().rev()`, `enumerate`, a window of two, a set of
//! the members seen, the least and the greatest, `first`, the slice after it): each is `List`'s
//! written definition (`lists.graph`), whose set the evaluator works out over the list as the
//! set it is in. Where the work of a field's definition is a step a `Vec` has (`sum`'s `first +
//! rest.sum`, `steps.rs`), the Rust is that step. Rust and the evaluator agree on lists of
//! several lengths, repeats, the extremes of `Int32` among them, and on floats, whose sum
//! depends on the order they are added in (`first + rest.sum` adds from the last member).

mod fields {
    graph::graph! {
        Fields: { xs: [Int32; _],
            total: xs.sum, order: xs.sorted, back: xs.reversed,
            numbered: xs.enumerated, neighbours: xs.pairs, unique: xs.is_unique,
            head: xs.first or 0, rest_len: xs.rest.len, rest: xs.rest, rest_total: xs.rest.sum };
        Fields.build.visible: true;
    }
}
use fields::*;

const FIELDS: &str = "Fields: { xs: [Int32; _],
    total: xs.sum, order: xs.sorted, back: xs.reversed,
    numbered: xs.enumerated, neighbours: xs.pairs, unique: xs.is_unique,
    head: xs.first or 0, rest_len: xs.rest.len, rest: xs.rest, rest_total: xs.rest.sum };";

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
        assert_eq!(written(f.rest()), evaluated(&lit, "rest"), "rest of {lit}");
        assert_eq!(f.rest_total().to_string(), evaluated(&lit, "rest_total"), "sum of the rest of {lit}");
    }
}

mod floats {
    graph::graph! {
        Floats: { xs: [F64; _], total: xs.sum, unique: xs.is_unique };
        Floats.build.visible: true;
        Least: { fs: NonEmpty: [F64; _], least: fs.min, most: fs.max };
        Least.build.visible: true;
        Least32: { ns: NonEmpty: [Int32; _], least: ns.min, most: ns.max };
        Least32.build.visible: true;
        Product: { ps: [Int32; <= 4], p: ps.product };
        Product.build.visible: true;
    }
}

const FLOATS: &str = "Floats: { xs: [F64; _], total: xs.sum, unique: xs.is_unique };
Least: { fs: NonEmpty: [F64; _], least: fs.min, most: fs.max };
Least32: { ns: NonEmpty: [Int32; _], least: ns.min, most: ns.max };
Product: { ps: [Int32; <= 4], p: ps.product };";

/// What the evaluator says of `s.field`, `s` the struct `of` given the list `xs` as its input
/// `input`.
fn evaluated_in(of: &str, input: &str, xs: &str, field: &str) -> String {
    let src = format!("{FLOATS}\nf: {of}: {{ {input}: {xs} }};\nr: f.{field};");
    let p = graph_compiler::Source::text(&src).evaluate().unwrap_or_else(|e| panic!("{src}: {e}"));
    p.show("r").unwrap_or_else(|e| panic!("{src}: {e}"))
}

/// A float as the language writes it (`1f64`, `-(0f64)`, `-2.5f64`).
fn float(x: f64) -> String {
    match x {
        0.0 if x.is_sign_negative() => "-(0f64)".into(),
        x => format!("{x}f64"),
    }
}

fn floats(xs: &[f64]) -> String {
    format!("[{}]", xs.iter().map(|x| float(*x)).collect::<Vec<_>>().join(", "))
}

#[test]
fn rust_and_the_evaluator_agree_on_floats() {
    use floats::*;
    let big = 10_000_000_000_000_000f64;
    for xs in [
        vec![],
        vec![-0.0],
        vec![0.0, -0.0],
        vec![-0.0, 0.0],
        vec![1.0, big, -big],
        vec![big, 1.0, -big],
        vec![0.1, 0.2, 0.3],
        vec![2.5, -1.0, 2.5],
    ] {
        // (the language writes `1e16` out: `10_000_000_000_000_000f64`)
        let lit = floats(&xs).replace("10000000000000000f64", "10_000_000_000_000_000f64");
        let f = Floats::new(FloatsInputs { xs: xs.clone().into() });
        if xs.is_empty() {
            // (OPEN_QUESTIONS 130 (a): a list known only by its set, `[F64; _]`, sums to its
            // members' `zero` when it is empty, `-(0f64)`; the empty list written alone, `[]`,
            // is a list of no set's members, and sums to `0`)
            assert_eq!(float(f.total()), "-(0f64)");
            assert_eq!(evaluated_in("Floats", "xs", &lit, "total"), "0");
        } else {
            assert_eq!(float(f.total()), evaluated_in("Floats", "xs", &lit, "total"), "sum of {lit}");
        }
        assert_eq!(f.unique().to_string(), evaluated_in("Floats", "xs", &lit, "unique"), "is_unique of {lit}");
        if xs.is_empty() {
            continue;
        }
        let l = Least::new(LeastInputs { fs: Fs::new(xs.clone().into()).unwrap() });
        assert_eq!(float(l.least()), evaluated_in("Least", "fs", &lit, "least"), "min of {lit}");
        assert_eq!(float(l.most()), evaluated_in("Least", "fs", &lit, "most"), "max of {lit}");
    }
}

#[test]
fn rust_and_the_evaluator_agree_on_min_max_and_product() {
    use floats::*;
    for xs in [vec![5], vec![3, -1, 7, 0], vec![i32::MIN, 2, i32::MAX, -9], vec![i32::MIN, i32::MIN, i32::MIN, i32::MIN]] {
        let lit = written(&xs);
        let l = Least32::new(Least32Inputs { ns: Ns::new(xs.clone().into()).unwrap() });
        assert_eq!(l.least().to_string(), evaluated_in("Least32", "ns", &lit, "least"), "min of {lit}");
        assert_eq!(l.most().to_string(), evaluated_in("Least32", "ns", &lit, "most"), "max of {lit}");
        let p = Product::new(ProductInputs { ps: Ps::new(xs.clone().into()).unwrap() });
        assert_eq!(p.p().to_string(), evaluated_in("Product", "ps", &lit, "p"), "product of {lit}");
    }
}
