//! The library's iteration helpers (book section 10): `enumerated`, `pairs` and `zip`, each a
//! list, so they chain; mapping and choosing stay `for`.

mod book_support;
use book_support::*;

#[test]
fn enumerated_pairs_positions() {
    shows(
        "v: [\"x\", \"y\", \"z\"].enumerated;",
        "v",
        "[[0, \"x\"], [1, \"y\"], [2, \"z\"]]",
    );
    shows("v: [].enumerated;", "v", "[]");
    // the same as walking the positions
    holds(
        "xs: [4, 5];\nok: xs.enumerated == [[i, xs[i]] for i in 0..xs.len];",
        "ok",
    );
}

#[test]
fn pairs_are_neighbours() {
    shows("v: [1, 2, 3].pairs;", "v", "[[1, 2], [2, 3]]");
    shows("v: [5].pairs;", "v", "[]");
    shows("v: [].pairs;", "v", "[]");
    shows("v: [b - a for [a, b] in [1, 4, 9].pairs];", "v", "[3, 5]");
}

#[test]
fn zip_stops_at_the_shorter() {
    shows(
        "v: (zip & { left: [1, 2, 3], right: [\"a\", \"b\"] }).value;",
        "v",
        "[[1, \"a\"], [2, \"b\"]]",
    );
    shows("v: (zip & { left: [], right: [1] }).value;", "v", "[]");
}

#[test]
fn helpers_chain() {
    shows(
        "thing: { items: [3, 1, 2] };\nv: thing.items.sorted.enumerated;",
        "v",
        "[[0, 1], [1, 2], [2, 3]]",
    );
    shows(
        "v: [3, 1, 2].sorted.pairs.enumerated;",
        "v",
        "[[0, [1, 2]], [1, [2, 3]]]",
    );
}

#[test]
fn a_map_from_enumerated_names() {
    shows(
        "names: [\"bo\", \"ann\"];\nplace: { [name, i] for [i, name] in names.enumerated };",
        "place",
        "{ ann: 1, bo: 0 }",
    );
}

// ---------------------------------------------------------------- on a list from Rust

// `enumerated`, `pairs` and `zip` of lists that arrive while the program runs need a range
// whose end arrives too, which has no run-time step yet: they are refused, not wrong.
#[test]
fn helpers_on_lists_from_rust_are_not_built_yet() {
    for f in [
        "e: xs.enumerated",
        "e: xs.pairs",
        "e: (zip & { left: xs, right: xs }).value",
    ] {
        let src = format!("s: {{ xs: [Int32 for _ in Finite], {f} }};\nexport s;\n");
        let c = graph_compiler::book::lower::compile_str(&src).expect("builds");
        let notes = c.book.map(|b| b.notes).unwrap_or_default();
        assert!(
            notes.iter().any(|n| n.contains("E-UNSUPPORTED")),
            "{f}: {notes:?}"
        );
    }
}
