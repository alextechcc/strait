//! Book section 4, "Data structures": lists, structs, taking apart, sameness and brands, tags.
//!
//! One test per claim the book makes about what a program gives or that it does not build;
//! a test of something not built yet is ignored with the feature it waits for, and one that
//! depends on an open question names it (`OPEN_QUESTIONS.md`).

use crate::s03_narrowing::POINT;
use crate::support::*;

// ---------------------------------------------------------------------------------------
// 4. Data structures
// ---------------------------------------------------------------------------------------

const PAIR: &str = "pair: [10, 20];\n";

#[test]
fn list_in_brackets_is_shown_in_brackets() {
    shows(PAIR, "pair", "[10, 20]");
}

#[test]
fn list_is_first_and_rest() {
    shows(PAIR, "pair.first", "10");
    shows(PAIR, "pair.rest.first", "20");
    shows(PAIR, "pair.rest.rest.len", "0");
}

#[test]
fn empty_list_has_len_zero() {
    shows("empty: [];", "empty.len", "0");
    shows("empty: [];", "empty", "[]");
}

#[test]
fn list_is_the_struct_it_is_short_for() {
    holds(
        &format!("{PAIR}ok: pair == (Cons: {{ first: 10, rest: Cons: {{ first: 20, rest: Empty }} }});"),
        "ok",
    );
}

#[test]
fn len_is_computed() {
    shows(PAIR, "pair.len", "2");
}

#[test]
fn list_with_a_rest() {
    let src = format!("{PAIR}longer: [1, 2, ..pair];");
    shows(&src, "longer", "[1, 2, 10, 20]");
    shows(&src, "longer.len", "4");
}

#[test]
fn each_position_has_its_own_set() {
    holds(
        "x: [Str, Int32]: [\"a\", 5];\nok: x[0] == \"a\" and x[1] == 5;",
        "ok",
    );
    fails("x: [Str, Int32]: [5, \"a\"];", "x");
}

#[test]
fn ampersand_works_position_by_position() {
    shows("x: [10, _]: [_, 20];", "x", "[10, 20]");
}

#[test]
fn length_is_ordinary_narrowing() {
    fails("x: [10, 20]: [10, 20, 30];", "x");
}

#[test]
fn lists_of_different_lengths_leave_nothing_at_all() {
    // "leaves nothing": not even the first member.
    fails("x: [10, 20]: [10, 20, 30];", "x.first");
}

#[test]
fn a_position_past_either_end_is_none() {
    // (decided 2026-11-27, DESIGN_EVENTS.md: was "a position can be read only when the
    // list is known to have it")
    shows(&format!("{PAIR}x: pair[2];"), "x", "None");
    shows(&format!("{PAIR}x: pair[-3];"), "x", "None");
    shows("x: [][0];", "x", "None");
    shows("x: [1][-2];", "x", "None");
    shows("x: [1][5];", "x", "None");
}

#[test]
fn a_position_below_zero_counts_from_the_end() {
    shows(&format!("{PAIR}x: pair[-1];"), "x", "20");
    shows(&format!("{PAIR}x: pair[-2];"), "x", "10");
    // a computed position below 0 counts from the end too: `xs[i - 1]` at `i = 0` is the
    // last member, not `None`
    shows("xs: [5, 6, 7];\ni: 0;\nx: xs[i - 1];", "x", "7");
    // a list kept as members, then a list after them
    shows("ys: [3, 4];\nxs: [1, 2, ..ys];\na: xs[-1];\nb: xs[3];\nc: xs[4];", "a", "4");
    shows("ys: [3, 4];\nxs: [1, 2, ..ys];\nb: xs[3];", "b", "4");
    shows("ys: [3, 4];\nxs: [1, 2, ..ys];\nc: xs[4];", "c", "None");
    // a list written as a struct
    shows("x: (Cons: { first: 1, rest: Empty })[1];", "x", "None");
    shows("x: (Cons: { first: 1, rest: Empty })[-1];", "x", "1");
}

#[test]
fn a_position_from_the_end_of_a_list_with_no_end_does_not_build() {
    does_not_build("n: [k for k in 0..];\nx: n[-1];");
    shows("n: [k for k in 0..];\nx: n[1000];", "x", "1000");
}

#[test]
fn position_counts_from_zero() {
    let src = "xs: [5, 6, 7];\ni: 2;\n";
    shows(&format!("{src}a: xs[0];"), "a", "5");
    shows(&format!("{src}a: xs[1];"), "a", "6");
    shows(&format!("{src}a: xs[i];"), "a", "7");
}

#[test]
fn len_counts_members() {
    shows("xs: [5, 6, 7];\nn: xs.len;", "n", "3");
}

#[test]
fn range_is_a_set_walked_in_order() {
    // `a..b` is the set of whole numbers from `a` to before `b`; a list of them is a walk
    shows("r: [x for x in 0..5];", "r", "[0, 1, 2, 3, 4]");
    holds("r: 3 is 0..5;", "r");
    shows("r: 5 is 0..5;", "r", "false");
    shows("r: (0..5).members;", "r", "[0, 1, 2, 3, 4]");
    shows("r: (0..5).len;", "r", "5");
}

#[test]
fn range_without_end_does_not_build() {
    // `1..` is a set with no end; a list walked from it has no end either, and is read a
    // member at a time
    shows("n: [x for x in 1..];\na: n[3];", "a", "4");
    shows("n: [x for x in 1..1001];\na: n[999];", "a", "1000");
    // a set is not a list: it has no positions
    fails("n: 1..1001;\na: n[999];", "a");
}

#[test]
fn part_of_a_list() {
    let ys = "ys: [0, 1, 2, 3, 4, 5, 6];\n";
    shows(&format!("{ys}a: ys[2..5];"), "a", "[2, 3, 4]");
    shows(&format!("{ys}a: ys[..3];"), "a", "[0, 1, 2]");
}

#[test]
fn list_rest_may_be_any_list_in_a_set() {
    holds(
        "Ints: [] | [Int32, ..Ints];\nok: match [1, 2] { _: Ints => true, _ => false };",
        "ok",
    );
}

// Structs

#[test]
fn new_struct_copies_and_replaces() {
    shows(
        "point: { x: 3, y: 4 };\np2: { ..point, x: 10 };",
        "p2",
        "{ x: 10, y: 4 }",
    );
}

#[test]
fn named_struct_is_a_type() {
    shows(
        &format!(
            "{POINT}mirror: {{ p: Point, flipped: Point: {{ x: p.y, y: p.x }} }};\n\
             there: (mirror: {{ p: {{ x: 1, y: 2 }} }}).flipped;"
        ),
        "there",
        "{ x: 2, y: 1 }",
    );
}

const INTERFACE: &str = "\
HasArea: { area: Float64 };
Circle:  { r: Float64, area: r * r * 3.0 };
Square:  { side: Float64, area: side * side };
measure: { shape: HasArea, twice: shape.area * 2.0 };
";

#[test]
fn struct_is_an_interface() {
    holds(
        &format!(
            "{INTERFACE}m1: (measure: {{ shape: Circle: {{ r: 1.float }} }}).twice;\n\
             ok: m1 == 6;"
        ),
        "ok",
    );
}

#[test]
fn any_struct_with_an_area_meets_the_interface() {
    holds(
        &format!(
            "{INTERFACE}m2: (measure: {{ shape: Square: {{ side: 2.float }} }}).twice;\n\
             ok: m2 == 8;"
        ),
        "ok",
    );
}

// Taking apart

const TAKE: &str = "\
pair:   [10, 20];
longer: [1, 2, ..pair];
point:  { x: 3, y: 4 };
";

#[test]
fn take_apart_a_list() {
    let src = format!("{TAKE}[one, two]: pair;");
    shows(&src, "one", "10");
    shows(&src, "two", "20");
}

#[test]
fn take_apart_first_and_rest() {
    let src = format!("{TAKE}[head, ..tail]: longer;");
    shows(&src, "head", "1");
    shows(&src, "tail", "[2, 10, 20]");
}

#[test]
fn take_apart_a_struct() {
    let src = format!("{TAKE}{{ x: left, y: up }}: point;");
    shows(&src, "left", "3");
    shows(&src, "up", "4");
}

#[test]
fn take_apart_only_the_field_wanted() {
    shows(&format!("{TAKE}{{ x: across }}: point;"), "across", "3");
}

#[test]
fn patterns_nest() {
    let src = format!("{TAKE}[[a, b], {{ y: c }}]: [pair, point];");
    shows(&src, "a", "10");
    shows(&src, "b", "20");
    shows(&src, "c", "4");
}

#[test]
fn name_in_a_pattern_narrows_the_name_beside_it() {
    let src = format!("{TAKE}limit: 10;\n[limit, x]: pair;");
    shows(&src, "limit", "10");
    shows(&src, "x", "20");
    // If the two differ, limit is never.
    fails(&format!("{TAKE}limit: 11;\n[limit, x]: pair;"), "limit");
}

#[test]
fn name_and_set_in_a_pattern() {
    shows(&format!("{TAKE}[n: > 5, m]: pair;"), "n", "10");
}

#[test]
fn set_after_underscore_names_nothing() {
    shows("[_: Str, k]: [\"a\", 1];", "k", "1");
    fails("[_: Str, j]: [1, 1];", "j");
}

#[test]
fn comparing_in_a_pattern() {
    shows(
        &format!("{TAKE}limit: 10;\n[== limit, z]: pair;"),
        "z",
        "20",
    );
    fails(&format!("{TAKE}limit: 11;\n[== limit, z]: pair;"), "z");
}

#[test]
fn value_that_does_not_fit_leaves_names_empty() {
    fails(&format!("{TAKE}[one]: pair;"), "one");
    // Every name in the pattern is left empty, not only the one whose piece failed.
    let src = format!("{TAKE}[n: > 50, m]: pair;");
    fails(&src, "n");
    fails(&src, "m");
}

#[test]
fn first_and_rest_pattern_fits_one_or_more() {
    let src = "[h, ..r]: [7];";
    shows(src, "h", "7");
    shows(src, "r", "[]");
    fails("[h, ..r]: [];", "h");
}

// Sameness and brands

#[test]
#[ignore = "OPEN_QUESTIONS #10"]
fn same_definition_is_the_same_struct() {
    holds(
        "A: { x: Int32, succ: x + 1 };\nB: { x: Int32, succ: x + 1 };\nok: A == B;",
        "ok",
    );
}

#[test]
#[ignore = "OPEN_QUESTIONS #10"]
fn field_names_are_part_of_a_struct() {
    holds(
        "A: { x: Int32, succ: x + 1 };\nC: { y: Int32, succ: y + 1 };\nok: A != C;",
        "ok",
    );
}

#[test]
fn two_uses_of_tag_are_never_equal() {
    let src = "metres: tag;\nfeet: tag;\n";
    shows(&format!("{src}ok: metres == feet;"), "ok", "false");
    shows(&format!("{src}ok: metres == metres;"), "ok", "true");
}

#[test]
fn brands_keep_structs_of_one_shape_apart() {
    let src = "\
metres: tag;
feet:   tag;
Metres: { unit: metres, value: Float64 };
Feet:   { unit: feet,   value: Float64 };
m: Metres: { value: 1.float };
";
    shows(
        &format!("{src}ok: match m {{ _: Feet => true, _ => false }};"),
        "ok",
        "false",
    );
    shows(
        &format!("{src}ok: match m {{ _: Metres => true, _ => false }};"),
        "ok",
        "true",
    );
    fails(
        &format!("{src}both: Metres: Feet: {{ value: 1.float }};"),
        "both.unit",
    );
}

#[test]
fn tag_is_equal_only_to_itself() {
    let src = "Odd: tag;\nEven: tag;\n";
    shows(&format!("{src}ok: Odd == Odd;"), "ok", "true");
    shows(&format!("{src}ok: Odd == Even;"), "ok", "false");
}
