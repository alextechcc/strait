//! Walking and looking inside (OPEN_QUESTIONS 7, decided): `for` walks lists only, always
//! said; a set keeps its members in a data field `members`; `fields` lists every field;
//! `keys` is gone; the library's `data` leaves out the fields that back notation; `..xs` may
//! stand anywhere in brackets; a map's names are data, never notation.

mod book_support;
use book_support::*;

#[test]
fn for_walks_only_lists() {
    shows("xs: [3, 1, 2];\nv: [x * 2 for x in xs];", "v", "[6, 2, 4]");
    // a container says which list it walks: `for` reads no field for it
    let bag =
        "Bag: { items: [Int32 for _ in Finite], members: items };\nb: Bag & { items: [5, 6] };\n";
    shows(
        &format!("{bag}v: [x * 2 for x in b.items];"),
        "v",
        "[10, 12]",
    );
    shows(
        &format!("{bag}v: [x * 2 for x in b.members];"),
        "v",
        "[10, 12]",
    );
    does_not_build(&format!("{bag}v: [x for x in b];"));
    // a text walks its characters, said
    does_not_build("v: [c for c in \"ab\"];");
    shows("v: [c for c in \"ab\".chars];", "v", "[\"a\", \"b\"]");
}

#[test]
fn a_list_has_no_members_field_and_is_walked_directly() {
    // a list that held itself as `members` would never end (section 8)
    does_not_build("v: [1, 2].members;");
    shows("v: [x for x in [1, 2]];", "v", "[1, 2]");
}

#[test]
fn a_set_is_walked_through_its_members_field() {
    let seen = "seen: in [\"cy\", \"ann\", \"bo\", \"ann\"];\n";
    shows(
        &format!("{seen}v: seen.members;"),
        "v",
        "[\"cy\", \"ann\", \"bo\"]",
    );
    shows(
        &format!("{seen}v: [s.upper for s in seen.members];"),
        "v",
        "[\"CY\", \"ANN\", \"BO\"]",
    );
    shows(&format!("{seen}v: seen.len;"), "v", "3");
    does_not_build(&format!("{seen}v: [s for s in seen];"));
}

#[test]
fn a_record_cannot_be_walked() {
    let point = "point: { x: 3, y: 4 };\n";
    does_not_build(&format!("{point}v: [p for p in point];"));
    // its fields are a list, and that is walked
    shows(
        &format!("{point}v: {{ [k, w * 2] for [k, w] in point.fields }};"),
        "v",
        "{ x: 6, y: 8 }",
    );
}

#[test]
fn fields_lists_everything() {
    // computed fields and operators too; not `type`, `graph` or `fields`
    shows(
        "r: { w: 3, h: 4, area: w * h };\nv: [k for [k, _] in r.fields];",
        "v",
        "[\"area\", \"h\", \"w\"]",
    );
    shows(
        "q: { x: 1, add: { left: _, right: _, value: NotMine } };\nv: [k for [k, _] in q.fields];",
        "v",
        "[\"add\", \"x\"]",
    );
    // `keys` is gone
    does_not_build("p: { x: 1 };\nv: p.keys;");
}

#[test]
fn data_leaves_out_notation_fields() {
    let q = "Q: { x: Int32, y: Int32, add: { left: _, right: _, value: NotMine }, repr: \"q\" };\nq: Q & { x: 1, y: 2 };\n";
    shows(
        &format!("{q}v: (data & {{ of: q }}).value;"),
        "v",
        "[[\"x\", 1], [\"y\", 2]]",
    );
    // `members` and `items` are ordinary data
    shows(
        "b: { items: [1], members: [1] };\nv: [k for [k, _] in (data & { of: b }).value];",
        "v",
        "[\"items\", \"members\"]",
    );
    // `same` and `by_fields` compare the data
    shows(
        &format!("{q}v: (same & {{ a: q, b: {{ x: 1, y: 2 }} }}).value;"),
        "v",
        "true",
    );
    let p = "P: { ..by_fields, x: Int32, y: Int32 };\n";
    shows(
        &format!("{p}v: (P & {{ x: 1, y: 2 }}) == (P & {{ x: 1, y: 2 }});"),
        "v",
        "true",
    );
    shows(
        &format!("{p}v: (P & {{ x: 1, y: 2 }}) < (P & {{ x: 1, y: 3 }});"),
        "v",
        "true",
    );
    // the library's `notation` and the compiler's list are one list
    let lib = graph_compiler::book::library::LIBRARY_SOURCE;
    let line = lib
        .lines()
        .find(|l| l.starts_with("notation:"))
        .expect("the library's notation");
    for n in graph_compiler::book::library::NOTATION {
        assert!(line.contains(&format!("\"{n}\"")), "{n} in {line}");
    }
    assert_eq!(
        line.matches('"').count(),
        2 * graph_compiler::book::library::NOTATION.len()
    );
}

#[test]
fn spread_anywhere_in_brackets() {
    let src = "xs: [1, 2];\nys: [5];\n";
    shows(&format!("{src}v: [0, ..xs, 9];"), "v", "[0, 1, 2, 9]");
    shows(&format!("{src}v: [..xs, ..ys];"), "v", "[1, 2, 5]");
    shows(
        &format!("{src}v: [..xs, 3, ..ys, 7];"),
        "v",
        "[1, 2, 3, 5, 7]",
    );
    // at the end it is the rest, as before
    shows(&format!("{src}v: [1, ..xs];"), "v", "[1, 1, 2]");
}

#[test]
fn map_key_add_is_not_an_operator() {
    // a name that comes as a pair is data: `+` reads only fields written in braces
    let m = "m: { [a, b] for [a, b] in [[\"add\", 1]] };\n";
    does_not_build(&format!("{m}r: m + m;"));
    shows(&format!("{m}r: m.add;"), "r", "1");
    shows(
        &format!("{m}r: (get & {{ from: m, at: \"add\" }}).value;"),
        "r",
        "1",
    );
}

#[test]
fn map_key_fields_is_refused() {
    for name in ["fields", "type", "graph"] {
        does_not_build(&format!("m: {{ [k, v] for [k, v] in [[\"{name}\", 1]] }};"));
    }
}

#[test]
fn a_list_has_fields_and_data() {
    // a list is a struct (section 4): its `fields` are those of its shape, `Cons` here
    let src = "a: [1, 2];\n";
    shows(
        &format!("{src}v: [k for [k, _] in a.fields];"),
        "v",
        "[\"cmp\", \"enumerated\", \"eq\", \"first\", \"len\", \"max\", \"min\", \"pairs\", \"repr\", \"rest\", \"reversed\", \"sorted\", \"sum\"]",
    );
    holds(
        &format!("{src}ok: (get & {{ from: a, at: \"sum\" }}).value == 3;"),
        "ok",
    );
    // `data` leaves out the fields that back notation
    shows(
        &format!("{src}v: [k for [k, _] in (data & {{ of: a }}).value];"),
        "v",
        "[\"enumerated\", \"first\", \"len\", \"max\", \"min\", \"pairs\", \"rest\", \"reversed\", \"sorted\", \"sum\"]",
    );
    // a list from Rust: the fields it is known to have, worked out as the program runs
    shows(
        "s: { xs: [Int32 for _ in Finite], ks: [k for [k, _] in xs.fields] };\nv: s.ks;",
        "v",
        "[\"cmp\", \"enumerated\", \"eq\", \"len\", \"pairs\", \"sorted\", \"sum\"]",
    );
}

#[test]
fn an_empty_list_has_fields() {
    shows(
        "v: [k for [k, _] in [].fields];",
        "v",
        "[\"cmp\", \"enumerated\", \"eq\", \"len\", \"pairs\", \"repr\", \"reversed\", \"sorted\"]",
    );
    shows(
        "v: [k for [k, _] in (data & { of: [] }).value];",
        "v",
        "[\"enumerated\", \"len\", \"pairs\", \"reversed\", \"sorted\"]",
    );
}
