//! The REPL answers with the library's view (book sections 10 and 13): data fields only,
//! breadth first within a budget; `:full` writes everything.

use graph_repl::repl::Repl;

/// The files the REPL here may include, by their paths from the repository's root (it reads
/// none from disk): the units library of section 11 and `pace`, which includes it.
const FILES: &[(&str, &str)] = &[
    (
        "crates/graph/examples/units/units.graph",
        include_str!("../../../graph/examples/units/units.graph"),
    ),
    (
        "crates/graph/examples/units_book/pace.graph",
        include_str!("../../../graph/examples/units_book/pace.graph"),
    ),
];

/// The units case study of section 11: `pace`, which includes the units library.
fn units() -> String {
    "include \"crates/graph/examples/units_book/pace.graph\";\n".to_string()
}

/// A REPL with `src` loaded, its `include`s read from `FILES`.
fn repl(src: &str) -> Repl {
    Repl::with_source_in(src, graph_repl::repl::Files::Given(FILES)).expect("loads")
}

fn quantities() -> String {
    let units = units();
    format!(
        "{units}\ntrip: Kilometres: {{ amount: 12.5 }};\ntime: Hours: {{ amount: 1 / 4 }};\nspeed: trip / time;\n"
    )
}

#[test]
fn the_repl_answers_with_the_view() {
    let mut r = repl(&quantities());
    let a = r.line("speed");
    assert!(a.starts_with("{ amount: 50, dims: {"), "{a}");
    assert!(!a.contains("add:"), "{a}");
    let f = r.line(":full speed");
    assert!(f.starts_with("{\n    ") && f.contains("dims: { A: 0,"), "{f}");
    assert_eq!(r.line("p: { x: 1, y: 2 };"), "");
    assert_eq!(r.line("p"), "{ x: 1, y: 2 }");
}
