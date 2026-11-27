//! The "total" design (design analysis, Part A; decided 2026-11-21): every program the
//! compiler accepts has a value for every name, in finitely many steps.
//!
//! - Rule 1: an empty value is an error where it is written, read or not (book section 3).
//! - Rule 2: a struct is a set of whole values; an empty field empties it (section 3).
//! - Rule 3: a name that mentions itself holds only what is built in finitely many steps
//!   (section 8): there are no endless values.
//! - Rule 4 (Rust inputs checked at the door) is tested with the Rust boundary.

use crate::support::*;

fn units(rest: &str) -> String {
    let units = crate::support::units();
    format!("{units}\ntrip: Kilometres: {{ amount: 12.5 }};\n{rest}")
}

// ---------------------------------------------------------------- rule 1

#[test]
fn rule1_an_empty_name_does_not_build_even_unread() {
    does_not_build("odd: Int8: > 200;\nc: 7;");
    does_not_build("n: 30;\nn: 31;");
    does_not_build("odd: Int8: > 200;\na: odd;\nb: a + 1;");
}

#[test]
fn rule1_a_field_worked_out_from_an_empty_value_does_not_build_unread() {
    does_not_build("odd: Int8: > 200;\nu: { k: Int32, m: odd + k };");
    does_not_build("u: { k: Int32, m: (Int8: > 200) + k };");
    does_not_build("s: { n: n - 1 };");
    does_not_build("m: { a: 1, a: 2 };");
}

#[test]
fn rule1_an_empty_set_as_a_pattern_fits_nothing() {
    // a pattern that is empty whatever it is given is a mistake (section 4)
    does_not_build("v: 5 is (Int8: > 200);");
    shows(
        "P: Int32 | (Int8: > 200);\nv: 5 is P;\nw: \"a\" is P;",
        "v",
        "true",
    );
    shows("P: Int32 | (Int8: > 200);\nw: \"a\" is P;", "w", "false");
}

#[test]
fn rule1_an_operator_with_no_answer_does_not_build_where_written() {
    // neither side's `mul` knows a temperature and a length (section 11)
    does_not_build(&units("bad: (DegreesC: { amount: 20 }) * trip;"));
    does_not_build(&units(
        "s: { k: Float64, bad: (DegreesC: { amount: 20 }) * trip };",
    ));
    builds(&units("ok: trip * 2;"));
}

#[test]
fn rule1_a_match_never_sees_an_empty_value() {
    does_not_build("m: match (Int8: > 200) { _ => 1 };");
    does_not_build("s: { k: Int8, m: match (k: > 200) { _ => 1 } };");
}

#[test]
fn rule1_an_arm_that_cannot_be_taken_may_give_never() {
    builds("sel: { k: Int8, r: match k { > 200 => never, _ => 0 } };");
    shows(
        "sel: { k: Int8, r: match k { > 200 => never, _ => 0 } };\nv: (sel: { k: 3 }).r;",
        "v",
        "0",
    );
}

#[test]
fn rule1_definitions_that_narrow_still_build() {
    // the structs whose `n` is an `Int8` (section 3)
    builds("small: { n: Int32, small: Int8: n };");
    does_not_build("small: { n: Int32, small: Int8: n };\nc: small: { n: 300 };");
    // fields whose sets mention each other start from a set: not empty
    builds("S: { lo: Int32: <= hi, hi: Int32: >= lo };\ns: S: { lo: 1, hi: 2 };");
    does_not_build("S: { lo: Int32: <= hi, hi: Int32: >= lo };\ns: S: { lo: 2, hi: 1 };");
    // a condition that does not hold
    does_not_build("S: { lo: Int32, hi: Int32, lo <= hi: true };\ns: S: { lo: 9, hi: 2 };");
}

// ---------------------------------------------------------------- rule 2

// A struct with an empty field is empty: built and tested already, in `s03_narrowing`
// (`struct_with_a_field_that_does_not_fit_is_never` and the tests after it, OPEN_QUESTIONS 2),
// `crates/graph-compiler/tests/errors_and_left.rs`
// (`a_struct_inside_a_struct_with_an_empty_computed_field_makes_both_empty`,
// `a_list_with_an_empty_struct_member_is_empty`) and the REPL's
// `a_struct_with_an_empty_field_is_never`. Here, its consequences under rule 1.
#[test]
fn rule2_a_struct_with_an_empty_field_does_not_build_where_written() {
    does_not_build("s: { a: Int8: > 100: < 50, b: 1 };");
    does_not_build("Room: { w: Int32, h: Int32, area: w * h };\nr: Room: { w: \"wide\" };");
    // held in a list, or in a field
    does_not_build("xs: [{ a: Int8: > 100: < 50 }];");
    does_not_build("o: { inner: { a: Int8: > 100: < 50 } };");
}

// ---------------------------------------------------------------- rule 3

#[test]
fn rule3_a_list_described_with_no_end_is_read_a_member_at_a_time() {
    // (was: every list ends, and these did not build) every read ends: a list that
    // mentions itself after a member written first is a description (section 8)
    shows("ones: [1, ..ones];\nx: ones[99];", "x", "1");
    shows("naturals: [0, ..[n + 1 for n in naturals]];\nx: naturals[7];", "x", "7");
    shows("powers: [1, ..[p * 2 for p in powers]];\nx: powers[10];", "x", "1024");
    // with nothing written first, asking for its first member never ends
    does_not_build("xs: [..xs];");
    // a set that mentions itself still holds only lists that end
    does_not_build("zs: [Int32, ..zs];");
    // a field is kept, and everything kept ends
    does_not_build("s: { xs: [1, ..xs] };");
}

#[test]
fn rule3_a_range_with_no_end_is_a_set() {
    // (was: a range needs an end) `1..` is the whole numbers from 1 up
    builds("r: 1..;");
    holds("r: 7 is 1..;", "r");
    shows("r: [x for x in 1..][3];", "r", "4");
    shows("r: [x for x in 1..5][3];", "r", "4");
}

#[test]
fn rule3_names_that_are_only_each_other_do_not_build() {
    does_not_build("a: b;\nb: a;");
    does_not_build("Y: Y;");
}

#[test]
fn rule3_a_set_that_mentions_itself_is_its_smallest_solution() {
    // `X: Int32 | X` is `Int32`, not everything
    shows("X: Int32 | X;\nv: 3 is X;", "v", "true");
    shows("X: Int32 | X;\nv: \"s\" is X;", "v", "false");
}

#[test]
fn rule3_sets_that_mention_themselves_hold_finite_values() {
    let ints = "Ints: [] | [Int32, ..Ints];\n";
    shows(&format!("{ints}v: [1, 2, 3] is Ints;"), "v", "true");
    shows(&format!("{ints}v: [] is Ints;"), "v", "true");
    shows(&format!("{ints}v: [1, \"a\"] is Ints;"), "v", "false");
    let tree = "Leaf: tag;\nTree: Leaf | { left: Tree, right: Tree };\n";
    shows(
        &format!("{tree}v: {{ left: Leaf, right: {{ left: Leaf, right: Leaf }} }} is Tree;"),
        "v",
        "true",
    );
    shows(
        &format!("{tree}v: {{ left: Leaf, right: 3 }} is Tree;"),
        "v",
        "false",
    );
}

#[test]
fn rule3_a_struct_that_combines_with_itself_has_a_value_when_it_ends() {
    let fact = "fact: { n: Nat, value: Int: match n {\n    0 | 1   => 1,\n    m: > 1 => m * (fact: { n: m - 1 }).value,\n} };\n";
    shows(&format!("{fact}f: (fact: {{ n: 5 }}).value;"), "f", "120");
    // combining that does not end has no value
    does_not_build(
        "up: { n: Int, value: Int: (up: { n: n + 1 }).value };\nv: (up: { n: 1 }).value;",
    );
}

#[test]
fn rule3_lists_that_read_themselves_by_position_end() {
    let powers = "powers: [1, ..[powers[i] * 2 for i in 0..63]];\n";
    shows(&format!("{powers}t: powers[10];"), "t", "1024");
    shows(&format!("{powers}t: powers.len;"), "t", "64");
    shows(
        &format!("{powers}Pow2: in powers;\nt: 4096 is Pow2;"),
        "t",
        "true",
    );
    let facts = "facts: [1, ..[facts[n - 1] * n for n in 1..10]];\n";
    shows(&format!("{facts}f: facts[5];"), "f", "120");
}

#[test]
fn rule3_every_list_is_a_list() {
    shows("v: [1, 2] is List;", "v", "true");
    shows(
        "powers: [1, ..[powers[i] * 2 for i in 0..63]];\nv: powers is List;",
        "v",
        "true",
    );
    // (was: `Finite: List;`, another name for `List`) `Finite` is gone from the library
    // (OPEN_QUESTIONS 48): `List` is every list, and every list ends
    assert!(!graph_compiler::book::library::LIBRARY_SOURCE.contains("Finite"));
}

// Q43: a list not known when compiling has a `len`, a whole number
#[test]
fn rule3_the_len_of_a_list_not_known_is_a_whole_number() {
    shows("xs: List;\nv: xs.len is Nat;", "v", "true");
    let s = "s: { xs: List, n: xs.len };\n";
    builds(s);
    shows(&format!("{s}v: (s: {{ xs: [4, 5] }}).n;"), "v", "2");
    shows(&format!("{s}v: (s: {{ xs: [] }}).n;"), "v", "0");
}
