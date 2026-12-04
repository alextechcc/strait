//! Section 4, "Ranges": `a..=b` is short for `a..b + 1`, and the set of a range's members is
//! written with `in`, like the set of any list. Section 10, "Said with what is there": what
//! other languages have a name for, said with patterns, `for` and the fields of a list.

use crate::support::*;

// ---------------------------------------------------------------- a..=b

#[test]
fn a_range_that_includes_its_end() {
    shows("r: (1..=5).members;", "r", "[1, 2, 3, 4, 5]");
    // it is short for `a..b + 1`
    holds("ok: (1..=5).members == (1..5 + 1).members;", "ok");
    holds("ok: (1..=5).members == (1..6).members;", "ok");
    shows("r: [x for x in 3..=3];", "r", "[3]");
    shows("r: [x for x in 3..=2];", "r", "[]");
    // the end may be anything worked out
    shows("n: 3; r: [i * i for i in 1..=n];", "r", "[1, 4, 9]");
    shows("n: 3; r: (0..=n - 1).members;", "r", "[0, 1, 2]");
}

#[test]
fn a_part_of_a_list_that_includes_its_end() {
    let src = "xs: [3, 1, 2, 5];\n";
    shows(&format!("{src}p: xs[..=1];"), "p", "[3, 1]");
    shows(&format!("{src}p: xs[1..=2];"), "p", "[1, 2]");
    shows(&format!("{src}i: 2; p: xs[1..=i];"), "p", "[1, 2]");
}

#[test]
fn a_range_with_no_end() {
    // `1..` is the set of whole numbers from 1 up (section 4); `1..=` says nothing
    builds("r: 1..;");
    holds("ok: 1000000 is 1..;", "ok");
    shows("ok: 0 is 1..;", "ok", "false");
    rejected("r: 1..=;");
}

#[test]
fn a_range_is_a_pattern_with_no_in() {
    // the set itself: `in` of a set is the set
    let src = "Digit: 0..=9;\n";
    holds(&format!("{src}ok: 7 is Digit;"), "ok");
    shows(&format!("{src}ok: 10 is Digit;"), "ok", "false");
    shows(&format!("{src}n: Digit.len;"), "n", "10");
    shows(
        "f: { n: Int, w: match n { 0..=9 => \"digit\", _ => \"more\" } };\nx: (f: { n: 4 }).w;",
        "x",
        "\"digit\"",
    );
    holds("ok: 7 is in 0..=9;", "ok");
}

#[test]
fn whole_numbers_are_walked_in_their_order() {
    // a set of whole numbers has an order: from its least member up
    shows("r: [x for x in in [3, 1, 2]];", "r", "[1, 2, 3]");
    shows("Small: Int: >= 2: <= 4;\nr: [x * 10 for x in Small];", "r", "[20, 30, 40]");
    shows("r: [n for n in Nat][..3];", "r", "[0, 1, 2]");
    // other sets have none: walk a list of their members
    does_not_build("r: [s for s in in [\"b\", \"a\"]];");
    shows("r: [s for s in (in [\"b\", \"a\"]).members];", "r", "[\"b\", \"a\"]");
    // in braces the order does not matter
    shows("r[k for k in in [\"a\", \"b\"]]: 0;", "r", "{ self[\"a\"]: 0, self[\"b\"]: 0 }");
}

// ---------------------------------------------------------------- in a..=b

#[test]
fn the_set_of_a_range() {
    let src = "Digit: in 0..=9;\n";
    holds(&format!("{src}ok: 7 is Digit;"), "ok");
    holds(&format!("{src}ok: 0 is Digit;"), "ok");
    holds(&format!("{src}ok: 9 is Digit;"), "ok");
    shows(&format!("{src}ok: 10 is Digit;"), "ok", "false");
    shows(&format!("{src}ok: -1 is Digit;"), "ok", "false");
    // whole numbers only, unlike the bounds `>= 0: <= 9`
    shows(&format!("{src}ok: (1 / 2) is Digit;"), "ok", "false");
    holds("ok: (1 / 2) is (>= 0: <= 9);", "ok");
    shows(&format!("{src}ok: \"7\" is Digit;"), "ok", "false");
    // made from a list, so it can be listed (section 8)
    shows(&format!("{src}n: Digit.len;"), "n", "10");
    shows(
        &format!("{src}m: Digit.members;"),
        "m",
        "[0, 1, 2, 3, 4, 5, 6, 7, 8, 9]",
    );
    // a name narrowed to it
    shows(&format!("{src}d: Digit: 4; e: d + 1;"), "e", "5");
    fails(&format!("{src}d: Digit: 12;"), "d");
}

#[test]
fn the_set_of_a_range_is_the_whole_numbers_between_its_ends() {
    // the same members as the bounds give
    let src = "Teen: in 13..20; T2: Int: >= 13: < 20;\n";
    holds(
        &format!("{src}ok: [x is Teen for x in 0..40] == [x is T2 for x in 0..40];"),
        "ok",
    );
    // two ranges together and apart
    // two ranges with nothing in common leave the empty set, which no name may be
    fails("A: in 0..=9; B: in 13..=19; AB: A: B;", "AB");
    holds("A: in 0..=20; B: in 13..=19; AB: A: B; ok: 15 is AB;", "ok");
    shows("A: in 0..=20; B: in 13..=19; AB: A: B; ok: 5 is AB;", "ok", "false");
    holds("A: in 0..=9; B: in 13..=19; AB: A | B; ok: 14 is AB;", "ok");
    shows("A: in 0..=9; B: in 13..=19; AB: A | B; ok: 11 is AB;", "ok", "false");
}

#[test]
fn a_long_range_costs_no_more_than_a_short_one() {
    // kept as its two ends: this was minutes of work when every member was kept
    let src = "Port: in 0..65536;\n";
    holds(&format!("{src}ok: 65535 is Port;"), "ok");
    shows(&format!("{src}ok: 65536 is Port;"), "ok", "false");
    shows(&format!("{src}n: Port.len;"), "n", "65536");
}

#[test]
fn a_range_as_a_count() {
    let src = "Some: [Str; in 1..=3];\n";
    holds(&format!("{src}ok: [\"a\"] is Some;"), "ok");
    holds(&format!("{src}ok: [\"a\", \"b\", \"c\"] is Some;"), "ok");
    shows(&format!("{src}ok: [] is Some;"), "ok", "false");
    shows(
        &format!("{src}ok: [\"a\", \"b\", \"c\", \"d\"] is Some;"),
        "ok",
        "false",
    );
    // the same set as the count written with bounds
    holds(
        "A: [Int32; in 1..=3]; B: [Int32; >= 1: <= 3];
         ok: [xs is A for xs in [[], [1], [1, 2, 3], [1, 2, 3, 4]]]
             == [xs is B for xs in [[], [1], [1, 2, 3], [1, 2, 3, 4]]];",
        "ok",
    );
}

#[test]
fn a_range_in_a_match() {
    // arms that are ranges: apart, and together they cover the value's set
    let src = "grade: { score: in 0..=100, letter: match score {
        in 90..=100 => \"A\",
        in 50..90   => \"B\",
        in 0..50    => \"C\",
    } };\n";
    shows(&format!("{src}g: (grade: {{ score: 77 }}).letter;"), "g", "\"B\"");
    shows(&format!("{src}g: (grade: {{ score: 100 }}).letter;"), "g", "\"A\"");
    shows(&format!("{src}g: (grade: {{ score: 0 }}).letter;"), "g", "\"C\"");
    fails(&format!("{src}g: (grade: {{ score: 101 }}).letter;"), "g");
    // a score the arms leave out is refused
    does_not_build(
        "grade: { score: in 0..=100, letter: match score {
            in 90..=100 => \"A\",
            in 0..50    => \"C\",
        } };",
    );
    // `is` with a range
    holds("x: 4; ok: x is in 0..=9;", "ok");
    shows("xs: [3, 1, 2, 5]; r: [x for x: in 2..=3 in xs];", "r", "[3, 2]");
}

// ---------------------------------------------------------------- said with what is there

#[test]
fn every_member_and_some_member() {
    let src = "xs: [3, 1, 2, 5];\n";
    holds(&format!("{src}ok: xs is [> 0; _];"), "ok");
    shows(&format!("{src}ok: xs is [> 1; _];"), "ok", "false");
    holds(&format!("{src}ok: xs is [.._, > 4, .._];"), "ok");
    shows(&format!("{src}ok: xs is [.._, > 5, .._];"), "ok", "false");
    holds(&format!("{src}ok: 5 is in xs;"), "ok");
    shows(&format!("{src}ok: 4 is in xs;"), "ok", "false");
    // of no members, every one fits and none does
    holds("ok: [] is [> 0; _];", "ok");
    shows("ok: [] is [.._, > 0, .._];", "ok", "false");
}

#[test]
fn counting_parts_and_ends() {
    let src = "xs: [3, 1, 2, 5];\n";
    shows(&format!("{src}n: [x for x: > 1 in xs].len;"), "n", "3");
    shows(&format!("{src}p: xs[..2];"), "p", "[3, 1]");
    shows(&format!("{src}p: xs[2..];"), "p", "[2, 5]");
    shows(&format!("{src}l: xs[xs.len - 1];"), "l", "5");
    shows(&format!("{src}[.._, l]: xs;"), "l", "5");
    shows(&format!("{src}t: xs.sorted.reversed[..2];"), "t", "[5, 3]");
    shows(&format!("{src}s: [x * x for x in xs].sum;"), "s", "39");
}

#[test]
fn two_values_and_several_lists() {
    shows("a: 4; b: 9; m: [a, b].min;", "m", "4");
    shows("a: 4; b: 9; m: [a, b].max;", "m", "9");
    shows("xs: [1, 2]; ys: [3]; all: [..xs, ..ys];", "all", "[1, 2, 3]");
    shows(
        "xss: [[1, 2], [3], []]; flat: [m for part in xss for m in part];",
        "flat",
        "[1, 2, 3]",
    );
    shows(
        "s: \"ab\"; t: (join: { parts: [s; 3], by: \"\" }).text;",
        "t",
        "\"ababab\"",
    );
    shows(
        "v: Missing; d: \"anon\"; r: match v { Missing => d, found => found };",
        "r",
        "\"anon\"",
    );
    // a step is a `for` over the positions
    shows("r: [i * 5 for i in 0..=4];", "r", "[0, 5, 10, 15, 20]");
    holds("Fives: in [i * 5 for i in 0..=4]; ok: 15 is Fives;", "ok");
}

// ---------------------------------------------------------------- what is not built

#[test]
fn an_input_in_a_range_whose_end_arrives_is_refused_not_let_through() {
    // known when compiling, the field is tested against both ends
    let src = "w: { n: UInt8, i: in 0..n, twice: i * 2 };\n";
    shows(&format!("{src}t: (w: {{ n: 4, i: 3 }}).twice;"), "t", "6");
    fails(&format!("{src}t: (w: {{ n: 4, i: 4 }}).twice;"), "t");
    // asked with `is`, it is built: two comparisons
    crate::support::source("w: { n: UInt8, i: Int32, ok: i is in 0..n }; w.build.visible: true;")
        .lower()
        .unwrap_or_else(|d| panic!("{}", d.message));
}
