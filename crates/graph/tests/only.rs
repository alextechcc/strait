//! Structs narrowed by the prelude's `Only` (book: Structs, "Saying a struct has no other
//! fields") in the Rust `graph!` writes: a plain Rust struct, a choice of two such structs a
//! plain `enum` with no field to tell them apart, and the same answers as the evaluator.

#[path = "../../graph-compiler/tests/sections/support.rs"]
mod book_support;
use book_support::*;

/// What `graph!` makes of a program, as text.
fn expand(src: &str) -> String {
    graph_codegen::expand(
        graph_compiler::Source::tokens(src.parse().expect("tokens")).relative_to(None),
        graph_codegen::Tooling::Without,
    )
    .to_string()
}

const SHAPES: &str = "
    Point: (Only: { of: { x: Int32, y: Int32 } }).value;
    norm: { p: Point, n: p.x * p.x + p.y * p.y };
    total: { ps: [Point; _], n: [p.x + p.y for p in ps].sum };
    Circle: (Only: { of: { r: Int32 } }).value;
    Square: (Only: { of: { side: Int32 } }).value;
    area: { shape: Circle | Square, value: match shape {
        c: Circle => c.r * c.r * 3,
        s: Square => s.side * s.side,
    } };
";

mod shapes {
    graph::graph! {
        Point: (Only: { of: { x: Int32, y: Int32 } }).value;
        norm: { p: Point, n: p.x * p.x + p.y * p.y };
        total: { ps: [Point; _], n: [p.x + p.y for p in ps].sum };
        Circle: (Only: { of: { r: Int32 } }).value;
        Square: (Only: { of: { side: Int32 } }).value;
        area: { shape: Circle | Square, value: match shape {
            c: Circle => c.r * c.r * 3,
            s: Square => s.side * s.side,
        } };
        export norm;
        export total;
        export area;
    }
}

#[test]
fn a_struct_narrowed_by_only_is_a_plain_rust_struct() {
    let code = expand(&format!("{SHAPES} export norm; export area;"));
    assert!(code.contains("pub struct Point { pub x : i32 , pub y : i32 , }"), "{code}");
    // the two shapes have no field in common and need none: an enum of the two structs
    assert!(code.contains("pub struct Circle { pub r : i32 , }"), "{code}");
    assert!(code.contains("pub struct Square { pub side : i32 , }"), "{code}");
    assert!(code.contains("(Circle) ,") && code.contains("(Square) ,"), "{code}");
    // nothing of the rule is left in Rust
    assert!(!code.contains("Only") && !code.contains("never"), "{code}");
}

#[test]
fn the_evaluator_and_rust_agree() {
    use shapes::*;
    for (x, y) in [(3, 4), (-2, 7), (0, 0)] {
        let mut g = Norm::new(NormInputs { p: Point { x, y } });
        let want = value(&format!("{SHAPES} v: (norm: {{ p: {{ x: {x}, y: {y} }} }}).n;"), "v");
        assert_eq!(g.settle().n().to_string(), want, "{x} {y}");
    }
    let ps = vec![Point { x: 1, y: 2 }, Point { x: 3, y: 4 }];
    let mut t = Total::new(TotalInputs { ps: graph::graph_std::VecList::from(ps) });
    let want = value(&format!("{SHAPES} v: (total: {{ ps: [{{ x: 1, y: 2 }}, {{ x: 3, y: 4 }}] }}).n;"), "v");
    assert_eq!(t.settle().n().to_string(), want);
    let mut a = Area::new(AreaInputs { shape: AreaShape::V0(Circle { r: 2 }) });
    let want = value(&format!("{SHAPES} v: (area: {{ shape: {{ r: 2 }} }}).value;"), "v");
    assert_eq!(a.settle().value().to_string(), want);
    a.set_shape(AreaShape::V1(Square { side: 5 }));
    let want = value(&format!("{SHAPES} v: (area: {{ shape: {{ side: 5 }} }}).value;"), "v");
    assert_eq!(a.settle().value().to_string(), want);
}

mod badge {
    graph::graph! {
        include "../graph-html/html.graph";
        Badge: (Only: { of: Component: { label: Str, view: span: { class: "badge", body: label } } }).value;
        card: { label: Str, page: (div: { body: [Badge: { label }] }).html };
        export card;
    }
}

#[test]
fn a_component_narrowed_by_only_writes_what_the_evaluator_writes() {
    let html = concat!(env!("CARGO_MANIFEST_DIR"), "/../graph-html/html.graph");
    let src = format!(
        "include {html:?};\n\
         Badge: (Only: {{ of: Component: {{ label: Str, view: span: {{ class: \"badge\", body: label }} }} }}).value;\n\
         card: {{ label: Str, page: (div: {{ body: [Badge: {{ label }}] }}).html }};\n\
         v: (card: {{ label: \"a<b\" }}).page;"
    );
    let want = value(&src, "v");
    let mut c = badge::Card::new(badge::CardInputs { label: "a<b".into() });
    assert_eq!(format!("{:?}", c.settle().page()), want);
}
