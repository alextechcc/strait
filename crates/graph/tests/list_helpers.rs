//! The library's iteration helpers (book section 10): `enumerated`, `pairs` and `zip`, each a
//! list, so they chain; mapping and choosing stay `for`.

#[path = "../../graph-compiler/tests/sections/support.rs"]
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

// `enumerated` and `pairs` of a list that arrives while the program runs: one step each.
mod helpers {
    graph::graph! {
        helpers: {
            xs:       [Int32 for _ in Finite],
            weighted: [i * x for [i, x] in xs.enumerated],
            rises:    [b - a for [a, b] in xs.pairs],
        };
        export helpers;
    }
}

#[test]
fn enumerated_and_pairs_run_on_lists_from_rust() {
    use graph::graph_std::VecList;
    use helpers::*;
    let mut g = Helpers::new(HelpersInputs {
        xs: VecList::from(vec![3, 1, 4]),
    });
    let s = g.settle();
    let w: Vec<i128> = s.weighted().iter().map(|x| *x as i128).collect();
    assert_eq!(w, [0, 1, 8]);
    let r: Vec<i128> = s.rises().iter().map(|x| *x as i128).collect();
    assert_eq!(r, [-2, 3]);
    g.set_xs(VecList::from(vec![5]));
    let s = g.settle();
    assert_eq!(s.weighted().len(), 1);
    assert!(s.rises().is_empty());
}

// `zip` of lists that arrive: a range whose end arrives (the shorter length), each position
// known to be below both lengths.
mod zipped {
    graph::graph! {
        z: { xs: [Int32 for _ in Finite], ys: [Int32 for _ in Finite],
             sums: [x + y for [x, y] in (zip & { left: xs, right: ys }).value] };
        export z;
    }
}

#[test]
fn zip_runs_on_lists_from_rust() {
    use graph::graph_std::VecList;
    use zipped::*;
    let mut g = Z::new(ZInputs {
        xs: VecList::from(vec![3, 1, 4]),
        ys: VecList::from(vec![10, 20]),
    });
    let z: Vec<i64> = g.settle().sums().iter().map(|x| *x as i64).collect();
    assert_eq!(z, [13, 21]);
    g.set_ys(VecList::from(vec![1, 1, 1, 1]));
    let z: Vec<i64> = g.settle().sums().iter().map(|x| *x as i64).collect();
    assert_eq!(z, [4, 2, 5]);
}
