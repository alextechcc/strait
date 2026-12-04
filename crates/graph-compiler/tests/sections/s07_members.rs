//! Walking and looking inside (OPEN_QUESTIONS 7, decided): `for` walks lists only, always
//! said; a set keeps its members in a data field `members`; `fields` lists every field;
//! `keys` is gone; the library's `data` leaves out the fields that back notation; `..xs` may
//! stand anywhere in brackets; a map's names are data, never notation.

use crate::support::*;

#[test]
fn for_walks_only_lists() {
    shows("xs: [3, 1, 2];\nv: [x * 2 for x in xs];", "v", "[6, 2, 4]");
    // a container says which list it walks: `for` reads no field for it
    let bag =
        "Bag: { items: [Int32; _], members: items };\nb: Bag: { items: [5, 6] };\n";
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
    // a struct's fields are walked as `[name, value]` pairs through `.fields`, not as the list
    // it holds
    shows(&format!("{bag}v: [k for [k, _] in b.fields];"), "v", "[\"items\", \"members\"]");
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
fn a_record_is_walked_as_its_pairs() {
    let point = "point: { x: 3, y: 4 };\n";
    shows(&format!("{point}v: [k for [k, _] in point.fields];"), "v", "[\"x\", \"y\"]");
    shows(&format!("{point}v: [[k, w] for [k, w] in point.fields];"), "v", "[[\"x\", 3], [\"y\", 4]]");
    // its fields are walked as pairs, a name and a value each
    let e = source(&format!("{point}v: [p for p in point.fields];")).evaluate().err().expect("refused");
    assert_eq!(e.code, "E-WALK");
    assert!(e.message.contains("`for [k, v] in s`"), "{}", e.message);
    // the pairs taken apart by a list pattern (OPEN_QUESTIONS 145)
    shows(&format!("{point}v: [[k, w] for [k, w] in point.fields];"), "v", "[[\"x\", 3], [\"y\", 4]]");
    // and a list as its members: there `x: P` is the member narrowed by `P`
    shows("xs: [1, 5, 9];\nv: [x for x: > 2 in xs];", "v", "[5, 9]");
    // and a struct can be made from what is walked
    shows(
        &format!("{point}v: {{ fields[k for [k, w] in point.fields]: w * 2 }};"),
        "v",
        "{ x: 6, y: 8 }",
    );
}

#[test]
fn fields_lists_everything() {
    // computed fields and operators too; not `graph` or `fields`
    shows(
        "r: { w: 3, h: 4, area: w * h };\nv: [k for [k, _] in r.fields];",
        "v",
        "[\"area\", \"h\", \"w\"]",
    );
    shows(
        "q: { x: 1, add: { left: _, right: _, value: 0 } };\nv: [k for [k, _] in q.fields];",
        "v",
        "[\"add\", \"x\"]",
    );
    // `keys` is gone
    does_not_build("p: { x: 1 };\nv: p.keys;");
}

#[test]
fn data_leaves_out_notation_fields() {
    let q = "Q: { x: Int32, y: Int32, repr: \"q\" };\nq: Q: { x: 1, y: 2 };\n";
    shows(
        &format!("{q}v: [[k, w] for [k, w] in q.fields for keep in match k is notation or k is in postlude.properties {{ true => [], false => [k] }}];"),
        "v",
        "[[\"x\", 1], [\"y\", 2]]",
    );
    // `members` and `items` are ordinary data
    shows(
        "b: { items: [1], members: [1] };\nv: [k for [k, _] in b.fields];",
        "v",
        "[\"items\", \"members\"]",
    );
    // a field named as an operator is data: the operators are tables, not fields
    shows(
        "q: { x: 1, add: 2 };\nv: [[k, w] for [k, w] in q.fields];",
        "v",
        "[[\"add\", 2], [\"x\", 1]]",
    );
    // `same` and `ordered_by_fields` compare the data
    shows(
        &format!("{q}v: (same: {{ a: q, b: {{ x: 1, y: 2 }} }}).value;"),
        "v",
        "true",
    );
    let p = "P: { x: Int32, y: Int32 };\n\
             operators.eq[pair: { left: P, right: P }]: equal_by_fields[pair];\n\
             operators.cmp[pair: { left: P, right: P }]: ordered_by_fields[pair];\n";
    shows(
        &format!("{p}v: (P: {{ x: 1, y: 2 }}) == (P: {{ x: 1, y: 2 }});"),
        "v",
        "true",
    );
    shows(
        &format!("{p}v: (P: {{ x: 1, y: 2 }}) < (P: {{ x: 1, y: 3 }});"),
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
    // a name that comes as a pair is data, as every field is: `+` reads `operators.add`
    let m = "m[a for [a, b] in [[\"add\", 1]]]: b;\n";
    does_not_build(&format!("{m}r: m + m;"));
    does_not_build(&format!("{m}r: m.add;"));
    shows(&format!("{m}r: m[\"add\"] or 0;"), "r", "1");
}

/// A walk after a name may give any name: none is kept back (OPEN_QUESTIONS 129, 131).
#[test]
fn a_pair_may_give_any_name() {
    shows("m[k for [k, v] in [[\"graph\", 1]]]: v;\ngot: m[\"graph\"] or 0;", "got", "1");
}

#[test]
fn a_list_is_walked_as_its_members() {
    // a list is walked member by member, not as its fields: there is no list of a value's
    // fields to read
    shows("v: [x for x in [1, 2]];", "v", "[1, 2]");
    shows("v: [x for x in []];", "v", "[]");
    shows("s: { xs: [Int32; _], twice: [x * 2 for x in xs] };\nv: (s: { xs: [3, 4] }).twice;", "v", "[6, 8]");
}
