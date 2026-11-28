//! The library's default view of a value (book section 10, `repr` and `display`), as `{:?}`
//! and the REPL write it.

use crate::support::*;

fn view(src: &str, path: &str) -> String {
    program(src)
        .view(path)
        .unwrap_or_else(|e| panic!("`{path}` has no view: {e}\n--- program ---\n{src}"))
}

fn full(src: &str, path: &str) -> String {
    program(src)
        .view_full(path)
        .unwrap_or_else(|e| panic!("`{path}` has no view: {e}\n--- program ---\n{src}"))
}

fn quantities() -> String {
    let units = crate::support::units();
    format!(
        "{units}\ntrip: Kilometres: {{ amount: 12.5 }};\ntime: Hours: {{ amount: 1 / 4 }};\nspeed: trip / time;\n"
    )
}

#[test]
fn a_quantity_prints_without_its_operators() {
    let src = quantities();
    let t = view(&src, "speed");
    assert_eq!(
        t,
        "{ amount: 50, dims: { A: 0, K: 0, cd: 0, kg: 0, m: 1, mol: 0, s: -1 }, \
         unit: { dims: {…}, offset: 0, scale: 5 / 18, short_name: \"km/h\" } }"
    );
    for op in [
        "add:", "sub:", "mul:", "div:", "eq:", "cmp:", "display:", "repr:",
    ] {
        assert!(!t.contains(op), "{t}");
    }
    // `{:?}` of a quantity, which gives no `repr`, is the same view
    let src = format!("{src}s: (format: {{ text: \"{{:?}}\", with: [speed] }}).value;\n");
    assert_eq!(value(&src, "s"), format!("{:?}", t));
}

#[test]
fn breadth_first_within_the_budget() {
    // the top level is written whole, then one depth at a time, each entry opened left to
    // right while the text stays within the budget
    let t = "a text that takes the room of the next depth";
    let src = &format!("deep: {{ a: 1, b: {{ c: 2, d: {{ e: 3, f: {{ g: \"{t}\", h: \"{t}\", i: \"{t}\" }} }} }} }};\n");
    let t = view(src, "deep");
    assert_eq!(t, "{ a: 1, b: { c: 2, d: { e: 3, f: {…} } } }");
    assert!(t.chars().count() <= 160);
    // a depth that fits is written
    assert_eq!(
        view("p: { x: 1, y: { z: 2 } };", "p"),
        "{ x: 1, y: { z: 2 } }"
    );
    // a list collapsed says how many members it has; an entry that does not fit stays
    // collapsed, and one no longer than its marker is written out
    let x = "x".repeat(32);
    let src = format!("w: {{ a: \"{x}\", b: \"{x}\", c: \"{x}\", xs: [[1000000, 2000000, 3000000], [4000000]] }};");
    let t = view(&src, "w");
    assert!(t.ends_with("xs: [[… 3 members], [4000000]] }"), "{t}");
    // a long list: its first ten members, then how many more
    assert_eq!(
        view("xs: [x for x in 0..25];", "xs"),
        "[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, … 15 more]"
    );
    // a long text is cut at 60 characters
    let long = "y".repeat(80);
    let t = view(&format!("t: {{ s: \"{long}\" }};"), "t");
    assert_eq!(t, format!("{{ s: \"{}…\" }}", "y".repeat(60)));
}

#[test]
fn short_entries_are_written_out() {
    // each entry of a depth is opened while the text fits: short pairs are written, the long
    // one stays collapsed, and nothing costs a marker longer than its members
    let big = format!(
        "[{}]",
        (0..40)
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    );
    let src = format!(
        "ps: [[\"cmp\", {{ a: 1, b: 2, c: 3, d: 4, e: 5, f: 6, g: 7, h: 8 }}], [\"long\", {big}], [\"first\", 1], [\"len\", 3]];"
    );
    let t = view(&src, "ps");
    assert!(t.contains("[\"first\", 1]"), "{t}");
    assert!(t.contains("[\"len\", 3]"), "{t}");
    assert!(!t.contains("[… 2 members]"), "{t}");
    assert!(t.chars().count() <= 160, "{t}");
}

#[test]
fn a_struct_repr_wins() {
    let src = "p: { x: 1, y: 2, repr: \"P(1, 2)\" };\n\
               s: (format: { text: \"{:?}\", with: [p] }).value;\n\
               q: { x: 1, y: 2 };\n\
               t: (format: { text: \"{:?}\", with: [q] }).value;\n";
    shows(src, "s", "\"P(1, 2)\"");
    shows(src, "t", "\"{ x: 1, y: 2 }\"");
    // the view itself writes data fields, not the struct's own `repr`
    assert_eq!(view(src, "p"), "{ x: 1, y: 2 }");
}

#[test]
fn display_is_opt_in() {
    shows(
        "s: (format: { text: \"{} {}\", with: [3, \"km\"] }).value;",
        "s",
        "\"3 km\"",
    );
    // a struct has `display` only when it gives one
    fails(
        "p: { x: 1 };\ns: (format: { text: \"{}\", with: [p] }).value;",
        "s",
    );
    shows(
        "p: { x: 1, display: \"one\" };\ns: (format: { text: \"{}\", with: [p] }).value;",
        "s",
        "\"one\"",
    );
    fails("s: (format: { text: \"{}\", with: [[1, 2]] }).value;", "s");
}

#[test]
fn full_view_writes_everything() {
    let src = quantities();
    // laid out as the card lays a value out: one field a line, a nested value on one line
    // when it fits, a list of plain values filling its lines
    let t = full(&src, "trip");
    assert!(t.starts_with("{\n    "), "{t}");
    assert!(t.contains("dims: { A: 0,"), "{t}");
    let xs = full("xs: [x for x in 0..40];", "xs");
    let members: Vec<&str> = xs.split([',', '\n', '[', ']']).map(str::trim).filter(|m| !m.is_empty()).collect();
    assert_eq!(members.len(), 40, "{xs}");
    assert!(xs.lines().count() > 3 && xs.lines().all(|l| l.len() <= 80), "{xs}");
    let long = "y".repeat(80);
    assert_eq!(full(&format!("t: \"{long}\";"), "t"), format!("\"{long}\""));
    // `{:#?}`
    let src = "xs: [x for x in 0..12];\ns: (format: { text: \"{:#?}\", with: [xs] }).value;\n";
    shows(src, "s", "\"[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]\"");
}

#[test]
fn a_list_shows_as_a_list() {
    assert_eq!(view("xs: [1, 2];", "xs"), "[1, 2]");
    let w = "w: Cons: { first: 10, rest: Cons: { first: 20, rest: Empty } };";
    assert_eq!(view(w, "w"), "[10, 20]");
    // `members` is a field like any other
    assert_eq!(
        view("b: { members: [5, 6], n: 2 };", "b"),
        "{ members: [5, 6], n: 2 }"
    );
}

// The REPL's answers are written with the view too: `crates/graph-repl/tests/repl_view.rs`.
