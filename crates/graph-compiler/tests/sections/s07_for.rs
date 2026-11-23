//! Book section 7, "Walking with for": lists written by `for`, structs from pairs, joins.
//!
//! One test per claim the book makes about what a program gives or that it does not build;
//! a test of something not built yet is ignored with the feature it waits for, and one that
//! depends on an open question names it (`OPEN_QUESTIONS.md`).

use crate::support::*;

// ---------------------------------------------------------------------------------------
// 7. Walking with for
// ---------------------------------------------------------------------------------------

pub(crate) const XS: &str = "xs: [3, 1, 2];\n";

#[test]
fn for_in_brackets_changes_each_member() {
    shows(
        &format!("{XS}doubled: [x * 2 for x in xs];"),
        "doubled",
        "[6, 2, 4]",
    );
}

#[test]
fn for_pattern_chooses_members() {
    shows(&format!("{XS}big: [x for x & > 1 in xs];"), "big", "[3, 2]");
}

#[test]
fn for_pattern_takes_members_apart() {
    shows(
        "pairs: [[1, \"one\"], [2, \"two\"]];\nfirsts: [a for [a, b] in pairs];",
        "firsts",
        "[1, 2]",
    );
}

#[test]
fn members_that_do_not_fit_the_pattern_are_left_out() {
    shows(
        "xs: [[1, 2], [3], [4, 5]];\nys: [a for [a, b] in xs];",
        "ys",
        "[1, 4]",
    );
}

#[test]
fn for_conditions_keep_members() {
    shows(
        &format!("{XS}evens: [x for x in xs, x % 2: 0];"),
        "evens",
        "[2]",
    );
}

#[test]
fn two_in_parts_give_every_combination() {
    shows(
        "grid: [[x, y] for x in 0..3, y in 0..2];",
        "grid",
        "[[0, 0], [0, 1], [1, 0], [1, 1], [2, 0], [2, 1]]",
    );
}

#[test]
fn name_in_two_in_parts_joins_two_walks() {
    shows(
        "prices: { apple: 3, pear: 2 };\ncounts: { apple: 4, pear: 5 };\n\
         cost: { [k, p * c] for [k, p] in prices, [k, c] in counts };",
        "cost",
        "{ apple: 12, pear: 10 }",
    );
}

#[test]
fn join_keeps_only_names_in_both() {
    shows(
        "prices: { apple: 3, pear: 2 };\ncounts: { apple: 4, kiwi: 5 };\n\
         cost: { [k, p * c] for [k, p] in prices, [k, c] in counts };",
        "cost",
        "{ apple: 12 }",
    );
}

#[test]
fn for_in_braces_walks_fields() {
    shows(
        "point: { x: 3, y: 4 };\ntwice: { [k, v * 2] for [k, v] in point };",
        "twice",
        "{ x: 6, y: 8 }",
    );
}

#[test]
fn field_name_as_a_value() {
    shows("s: { [.x, 1] for _ in [0] };", "s", "{ x: 1 }");
}

#[test]
fn two_pairs_with_one_name_and_one_value_give_one_field() {
    shows(
        "s: { [k, 1] for k in [.a, .a, .b] };",
        "s",
        "{ a: 1, b: 1 }",
    );
}

#[test]
fn two_values_for_one_name_give_not_unique() {
    holds(
        "s: { [k, v] for [k, v] in [[.a, 1], [.a, 2]] };\nok: s == NotUnique;",
        "ok",
    );
}

#[test]
fn walk_the_positions_to_have_them() {
    shows(
        &format!("{XS}numbered: [[i, xs[i]] for i in 0..xs.len];"),
        "numbered",
        "[[0, 3], [1, 1], [2, 2]]",
    );
}

#[test]
fn list_of_any_number_of_int32s() {
    let l = "L: [Int32; _];\n";
    holds(
        &format!("{l}ok: match [1, 2, 3] {{ _ & L => true, _ => false }};"),
        "ok",
    );
    holds(
        &format!("{l}ok: match [] {{ _ & L => true, _ => false }};"),
        "ok",
    );
    shows(
        &format!("{l}ok: match [\"a\"] {{ _ & L => true, _ => false }};"),
        "ok",
        "false",
    );
}

#[test]
fn for_walks_lists_and_structs() {
    does_not_build("xs: [x for x in 5];");
    // a struct is walked as its `[name, value]` pairs
    shows("point: { x: 3, y: 4 };\nxs: [v for [_, v] in point];", "xs", "[3, 4]");
}
