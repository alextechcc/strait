//! Lists not known when compiling, taken apart and put together as the book writes them
//! (chapters "Data structures", "Match" and "State"): `[..xs, new]`, `[.._, last]` in a
//! `match`, `List: [T; _]`, and a filter whose pattern is narrowed by a field.

use crate::support::*;

#[test]
fn a_member_added_at_the_end_of_a_list_not_known_yet() {
    // inside a narrowing, `was.items` is not known when `add` is checked
    let src = "Model: { items: [Int; _] };\n\
               add: { was: Model, new: Int, now: Model: { items: [..was.items, new] } };\n\
               a: (add: { was: { items: [1] }, new: 2 }).now.items;\n\
               b: (add: { was: { items: [] }, new: 7 }).now.items;";
    shows(src, "a", "[1, 2]");
    shows(src, "b", "[7]");
}

#[test]
fn parts_not_known_yet_in_any_place() {
    let src = "f: { xs: [Int; _], ys: [Int; _], all: [0, ..xs, 5, ..ys, 9], n: all.len };\n\
               a: (f: { xs: [1, 2], ys: [] }).all;\n\
               n: (f: { xs: [1, 2], ys: [3] }).n;";
    builds(src);
    shows(src, "a", "[0, 1, 2, 5, 9]");
    shows(src, "n", "6");
}

#[test]
fn the_parts_members_must_fit_where_they_go() {
    // a text added to a list of numbers is not in `Model`
    does_not_build(
        "Model: { items: [Int; _] };\n\
         add: { was: Model, now: Model: { items: [..was.items, \"x\"] } };\n\
         a: (add: { was: { items: [1] } }).now.items;",
    );
}

#[test]
fn the_last_member_of_a_list_not_known_yet() {
    let src = "last: { xs: [Int; _], out: match xs { [] => 0, [.._, l] => l + 1 } };\n\
               a: (last: { xs: [] }).out;\n\
               b: (last: { xs: [4, 7] }).out;";
    builds(src);
    shows(src, "a", "0");
    shows(src, "b", "8");
}

#[test]
fn arms_over_a_list_not_known_yet_must_cover_every_list() {
    // a list of two or more fits no arm
    does_not_build("f: { xs: [Int; _], out: match xs { [] => 0, [a] => a } };");
    // the first and the rest cover every list too
    builds("f: { xs: [Int; _], out: match xs { [] => 0, [a, .._] => a } };");
    builds("f: { xs: [Int; _], out: match xs { [] => 0, [a] => a, [a, b, .._] => a + b } };");
}

#[test]
fn every_list_of_a_set_of_lists_is_a_list() {
    // `List: [T; _]` is `[T; _]`: its members keep their set, so a walk of it can add
    let src = "Inc: id; Reset: id;\n\
               counter: { events: List: [Inc | Reset; _],\n\
                 resets: [at for [at, Reset] in events.enumerated],\n\
                 plus: [at + 1 for at in resets] };\n\
               t: { xs: [Inc | Reset; _], r: (counter: { events: xs }).plus };\n\
               a: (counter: { events: [Inc, Reset, Reset] }).plus;";
    builds(src);
    shows(src, "a", "[2, 3]");
}

#[test]
fn a_filter_narrowed_by_a_field_around_it() {
    // what follows `:` in a pattern is a set, so `n` is the row's own
    let src = "Add: id;\nItem: Add | { toggle: Nat };\n\
               row: { n: Nat, events: [Item; _], flips: [e for e: { toggle: n } in events].len };\n\
               a: (row: { n: 1, events: [Add, { toggle: 1 }, { toggle: 0 }, { toggle: 1 }] }).flips;";
    builds(src);
    shows(src, "a", "2");
}

#[test]
fn a_caret_with_nothing_hidden_says_which_name_to_write() {
    let e = source(
        "Add: id;\nItem: Add | { toggle: Nat };\n\
         row: { n: Nat, events: [Item; _], flips: [e for e: { toggle: ^n } in events].len };",
    )
    .evaluate()
    .err()
    .expect("`^n` names nothing");
    assert_eq!(e.code, "E-NAME");
    assert!(e.text().contains("`n` already names the one there is"), "{}", e.text());
}

/// What a `match` on a set gives when its arms give lists (`[] | [Str]`), walked by a later
/// `in` part: a set of lists is walked as every list in it.
const NODES: &str = "nodes: { of: _, out: match of {\n    \"\" => [],\n    w: Str => [w],\n    k: Int => [k, k],\n    other => [other],\n} };\n";

#[test]
fn a_set_of_lists_is_walked_as_every_list_in_it() {
    // `[] | [Str]` is the lists of at most one text: walked as one set of lists
    let src = format!("{NODES}a: [m for m in (nodes: {{ of: Str }}).out];");
    assert_eq!(type_of(&src, "a"), "[] | [Str]");
    // walked by a later `in` part, member by member
    let src = format!("{NODES}b: [m for one in [Str, \"b\"], m in (nodes: {{ of: one }}).out];");
    assert_eq!(type_of(&src, "b"), "[\"b\"] | [Str, \"b\"]");
    // alternatives of other lengths (`[Int, Int]`) are each walked
    let src = format!("{NODES}c: [m for one in [Str | Int], m in (nodes: {{ of: one }}).out];");
    let c = type_of(&src, "c");
    assert!(c.contains("[Int, Int]") && c.contains("[Str]"), "{c}");
}

#[test]
fn a_text_written_with_holes_is_in_the_texts_its_written_pieces_say() {
    // `f"{n} points"` is never "": the arm for "" is left nothing
    let src = format!("{NODES}n: Str;\nt: f\"{{n}} points\";\nempty: t is \"\";\nout: (nodes: {{ of: t }}).out;");
    shows(&src, "empty", "false");
    assert_eq!(type_of(&src, "out"), "[r\"(?s:.*) points\"]");
    // a text that is only a hole may be "": both arms
    let src = format!("{NODES}n: Str;\nout: (nodes: {{ of: f\"{{n}}\" }}).out;");
    assert_eq!(type_of(&src, "out"), "[] | [Str]");
}
