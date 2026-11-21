//! The two shapes of a list, `Empty` and `Cons` (OPEN_QUESTIONS 6, book section 10 "Lists").

mod book_support;
use book_support::*;

const WRITTEN: &str =
    "written_out: Cons & { first: 10, rest: Cons & { first: 20, rest: Empty } };   // [10, 20]\n";

#[test]
fn a_list_written_out_names_its_shapes() {
    // `len` follows from the shape named at each level
    shows(WRITTEN, "written_out.len", "2");
    shows(WRITTEN, "written_out.sum", "30");
    shows(WRITTEN, "written_out.first", "10");
    shows(WRITTEN, "written_out.rest.first", "20");
    // it is the same as the list in brackets
    holds(&format!("{WRITTEN}ok: written_out == [10, 20];"), "ok");
    holds(&format!("{WRITTEN}ok: [10, 20] == written_out;"), "ok");
    // and list patterns take it apart
    shows(
        &format!("{WRITTEN}h: match written_out {{ [] => 0, [a, ..r] => a }};"),
        "h",
        "10",
    );
    shows(
        &format!("{WRITTEN}s: match written_out {{ [a, b] => a + b, _ => 0 }};"),
        "s",
        "30",
    );
    shows(
        &format!("{WRITTEN}s: match written_out {{ [a] => a, _ => 0 }};"),
        "s",
        "0",
    );
}

#[test]
fn list_and_only_first_rest_is_ambiguous_or_not_a_list() {
    // structs are open: `{ len: 0 }` does not rule out a `first`, so `List & { first, rest }`
    // could be either shape
    assert_eq!(
        type_of("n: (List & { first: 10, rest: [20] }).len;", "n"),
        "0 | 2"
    );
    // saying the length picks the shape
    shows(
        "n: (List & { first: 10, rest: [20], len: 2 }).len;",
        "n",
        "2",
    );
    // a struct with `first` and `rest` and nothing else is not a list: no `len`
    does_not_build("c: { first: 10, rest: [20] };\nn: c.len;");
    // and it fits no list pattern
    shows(
        "c: { first: 10, rest: [20] };\nm: match (c) { [] => 0, [x, ..r] => x, _ => 99 };",
        "m",
        "99",
    );
}

#[test]
fn cons_is_a_list_known_not_empty() {
    let f =
        "f: { xs: Cons & [Int32 for _ in Finite], top: xs.first, low: xs.min, high: xs.max };\n";
    shows(&format!("{f}r: (f & {{ xs: [3, 1, 7] }}).top;"), "r", "3");
    shows(&format!("{f}r: (f & {{ xs: [3, 1, 7] }}).low;"), "r", "1");
    shows(&format!("{f}r: (f & {{ xs: [3, 1, 7] }}).high;"), "r", "7");
    // the empty list is not in `Cons`
    fails(&format!("{f}r: (f & {{ xs: [] }}).top;"), "r");
    // without `Cons`, the list may be empty: `min` is refused
    does_not_build("g: { xs: [Int32 for _ in Finite], low: xs.min };");
    holds("ok: [1, 2] is Cons;", "ok");
    holds(
        "ok: match [] is Cons { true => false, false => true };",
        "ok",
    );
}

#[test]
fn brackets_are_empty_and_cons() {
    // `[]` is short for `Empty`, `[a, ..r]` for `Cons & { first: a, rest: r }`
    holds("ok: [] is Empty;", "ok");
    holds("ok: [1, 2] is Cons;", "ok");
    holds("ok: [] == Empty;", "ok");
    holds("ok: [5] == (Cons & { first: 5, rest: Empty });", "ok");
    holds(
        "r: [1, 2];\nok: [0, ..r] == (Cons & { first: 0, rest: r });",
        "ok",
    );
    shows("e: List & Empty;\nn: e.len;", "n", "0");
    // `List` is the two shapes
    holds("ok: [1] is List;", "ok");
    holds("ok: [] is List;", "ok");
}
