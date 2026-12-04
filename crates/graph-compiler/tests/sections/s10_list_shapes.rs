//! A list is a record whose entries are at `0..len` (OPEN_QUESTIONS 159, book section 10
//! "Lists"): `List: { len: Nat, self[i: Nat: < len]: _, first: self[0], rest: self[1..] }`.

use crate::support::*;

const WRITTEN: &str =
    "written_out: List: { len: 2, self[0]: 10, self[1]: 20 };   // [10, 20]\n";

#[test]
fn a_list_written_out_is_a_record_of_list() {
    shows(WRITTEN, "written_out.len", "2");
    shows(WRITTEN, "written_out.sum", "30");
    shows(WRITTEN, "written_out.first", "10");
    shows(WRITTEN, "written_out.rest.first", "20");
    shows(&format!("{WRITTEN}x: written_out[1];"), "x", "20");
    shows(&format!("{WRITTEN}x: written_out[-1];"), "x", "20");
    shows(&format!("{WRITTEN}x: written_out[2];"), "x", "None");
    shows(&format!("{WRITTEN}s: [x * 2 for x in written_out];"), "s", "[20, 40]");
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
    // the empty list written out
    holds("ok: (List: { len: 0 }) == [];", "ok");
}

#[test]
fn a_list_has_no_holes() {
    // an entry at a key that is no position below `len`: no such list
    does_not_build("xs: List: { len: 1, self[0]: 1, self[3]: 4 };\nn: xs.sum;");
    // a position below `len` with no entry written is any value: a set of lists
    shows("xs: List: { len: 2, self[0]: 1 };\nn: xs.len;", "n", "2");
}

#[test]
fn first_and_rest_are_written_from_the_entries() {
    // `first` is the entry at 0, `None` past the end; `rest` is the part after it
    shows("x: [].first;", "x", "None");
    shows("x: [].rest;", "x", "[]");
    shows("x: [7].rest;", "x", "[]");
    shows("x: [7, 8, 9].rest;", "x", "[8, 9]");
    // a record with `first` and `rest` and nothing else is not a list: no `len`
    does_not_build("c: { first: 10, rest: [20] };\nn: c.len;");
    // and it fits no list pattern
    shows(
        "c: { first: 10, rest: [20] };\nm: match (c) { [] => 0, [x, ..r] => x, _ => 99 };",
        "m",
        "99",
    );
}

#[test]
fn non_empty_is_a_list_known_not_empty() {
    let f =
        "f: { xs: NonEmpty: [Int32; _], top: xs.first, low: xs.min, high: xs.max };\n";
    shows(&format!("{f}r: (f: {{ xs: [3, 1, 7] }}).top;"), "r", "3");
    shows(&format!("{f}r: (f: {{ xs: [3, 1, 7] }}).low;"), "r", "1");
    shows(&format!("{f}r: (f: {{ xs: [3, 1, 7] }}).high;"), "r", "7");
    // the empty list is not in `NonEmpty`
    fails(&format!("{f}r: (f: {{ xs: [] }}).top;"), "r");
    // without `NonEmpty`, the list may be empty: `min` is refused
    does_not_build("g: { xs: [Int32; _], low: xs.min };");
    does_not_build("m: [].min;");
    holds("ok: [1, 2] is NonEmpty;", "ok");
    holds(
        "ok: match [] is NonEmpty { true => false, false => true };",
        "ok",
    );
}

#[test]
fn brackets_are_records_of_list() {
    // `[]` is short for `List: { len: 0 }`, `[a, b]` for `List: { len: 2, self[0]: a,
    // self[1]: b }`
    holds("ok: [] is (List: { len: 0 });", "ok");
    holds("ok: [5] == (List: { len: 1, self[0]: 5 });", "ok");
    shows("e: List: { len: 0 };\nn: e.len;", "n", "0");
    holds("ok: [1] is List;", "ok");
    holds("ok: [] is List;", "ok");
}

/// A set of lists is a set of records (`len` and the entries at `0..len`), and each arm of a
/// `match` takes from it what its pattern holds, part by part: what the arms leave is said by
/// its `len` and its entries, and nothing left means the arms cover it.
#[test]
fn arms_take_lists_apart_as_records() {
    // `[]` takes the length 0, `[x]` the length 1, `[x, y, ..r]` every length from 2
    shows(
        "f: { parts: List, n: match parts { [] => 0, [x] => 1, [x, y, ..r] => 2 } };\nout: (f: { parts: [1, 2] }).n;",
        "out",
        "2",
    );
    // `[]` first leaves the lists of length 1 or more, which `[true, ..r]` and `[false, ..r]`
    // take apart by their entry at 0
    shows(
        "f: { parts: [Bool; _], n: match parts { [true, ..r] => 0, [false, ..r] => 1, [] => 2 } };\nout: (f: { parts: [false] }).n;",
        "out",
        "1",
    );
    // a list known not to be empty needs no arm for `[]`
    shows("f: { parts: NonEmpty, n: match parts { [x, ..r] => x } };\nout: (f: { parts: [7] }).n;", "out", "7");
    // a list of sets of lists, taken apart at each position
    let pair = "f: { cur: List, want: List, n: match [cur, want] {\n\
                    [_, []] => 0,\n\
                    [[], [w, ..l]] => 1,\n\
                    [[c, ..m], [w, ..l]] => 2,\n\
                } };\n\
                out: (f: { cur: [], want: [3] }).n;";
    shows(pair, "out", "1");
    // what no arm takes is named by what is left of it
    let e = source("f: { parts: List, n: match parts { [x] => 1, [] => 0 } };\nout: (f: { parts: [] }).n;")
        .evaluate()
        .err()
        .expect("the arms leave the lists of length 2 or more");
    assert!(e.message.contains(">= 2"), "{e}");
    let e = source("f: { parts: List, n: match parts { [] => 0, [x, y, ..r] => 2 } };\nout: (f: { parts: [] }).n;")
        .evaluate()
        .err()
        .expect("the arms leave the lists of length 1");
    assert!(e.message.contains("[_]"), "{e}");
}
