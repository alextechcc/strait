//! The REPL answers with the library's view (book sections 10 and 13): data fields only,
//! breadth first within a budget; `:full` writes everything.

use cargo_graph::repl::Repl;

const UNITS: &str = include_str!("../../graph/examples/units_book/units.graph");

fn quantities() -> String {
    format!(
        "{UNITS}\ntrip: Kilometres & {{ amount: 12.5 }};\ntime: Hours & {{ amount: 1 / 4 }};\nspeed: trip / time;\n"
    )
}

#[test]
fn the_repl_answers_with_the_view() {
    let mut r = Repl::with_source(&quantities()).unwrap();
    let a = r.line("speed");
    assert!(a.starts_with("{ amount: 50, dims: {"), "{a}");
    assert!(!a.contains("add:"), "{a}");
    let f = r.line(":full speed");
    assert!(f.contains("unit: { dims: { A: 0,"), "{f}");
    assert_eq!(r.line("p: { x: 1, y: 2 };"), "");
    assert_eq!(r.line("p"), "{ x: 1, y: 2 }");
}
