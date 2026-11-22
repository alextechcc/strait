//! Conformance tests for `Language.md` section 9: operators and comparisons read from
//! fields (`add` `sub` `mul` `div` `rem`, `eq`, `cmp`), `NotMine`, and `by_fields`.
//!
//! One test per claim the book makes about what a program gives or that it does not build.
//! Nothing is built yet, so every test is ignored with the feature it waits for; a test
//! that depends on an open question names it (`OPEN_QUESTIONS.md`).

use crate::support::*;

const VEC2: &str = "\
Vec2: { x: Rational, y: Rational };
Vec2: { add: { left: _, right: _, value: match [left, right] {
    [a & Vec2, b & Vec2] => Vec2 & { x: a.x + b.x, y: a.y + b.y },
    _                    => NotMine,
} } };

p: Vec2 & { x: 1, y: 2 };
q: p + p;
";

#[test]
fn struct_gives_its_own_plus() {
    shows(VEC2, "q.x", "2");
    shows(VEC2, "q.y", "4");
}

#[test]
fn sum_of_two_vec2s_is_a_vec2() {
    holds(
        &format!("{VEC2}ok: match q {{ _ & Vec2 => true, _ => false }};"),
        "ok",
    );
    shows(&format!("{VEC2}r: q + p;"), "r.x", "3");
}

#[test]
fn operator_is_the_field_read_with_left_and_right() {
    shows(
        &format!("{VEC2}r: (p.add & {{ left: p, right: p }}).value;"),
        "r.y",
        "4",
    );
}

#[test]
fn neither_side_answering_gives_never() {
    // Vec2's add answers NotMine for a number, and a number's add does not know a Vec2.
    fails(&format!("{VEC2}r: p + 1;"), "r");
    fails(&format!("{VEC2}r: 1 + p;"), "r");
}

#[test]
fn a_side_answers_not_mine_for_pairs_it_does_not_know() {
    holds(
        &format!("{VEC2}ok: (p.add & {{ left: p, right: 1 }}).value == NotMine;"),
        "ok",
    );
    holds(
        &format!("{VEC2}ok: (2.mul & {{ left: 2, right: p }}).value == NotMine;"),
        "ok",
    );
}

#[test]
fn both_sides_must_have_the_field() {
    does_not_build("s: { a: 1 };\nt: s + s;");
    does_not_build("s: { a: 1 };\nt: s * 2;");
    does_not_build("s: { a: 1 };\nt: 2 * s;");
}

#[test]
fn struct_without_mul_cannot_be_multiplied() {
    does_not_build(&format!("{VEC2}r: p * p;"));
}

#[test]
fn number_side_answers_not_mine_and_the_other_side_gives_the_result() {
    let src = "\
V: { x: Rational };
V: { mul: { left: _, right: _, value: match [left, right] {
    [a & V, n & Numeric] => V & { x: a.x * n },
    [n & Numeric, a & V] => V & { x: a.x * n },
    _                    => NotMine,
} } };
v: V & { x: 3 };
";
    shows(&format!("{src}r: v * 2;"), "r.x", "6");
    shows(&format!("{src}r: 2 * v;"), "r.x", "6");
}

#[test]
fn minus_before_a_name_is_times_minus_one() {
    shows("x: 5;\ny: -x;", "y", "-5");
    let src = "\
V: { x: Rational };
V: { mul: { left: _, right: _, value: match [left, right] {
    [a & V, n & Numeric] => V & { x: a.x * n },
    _                    => NotMine,
} } };
v: V & { x: 3 };
w: -v;
";
    shows(src, "w.x", "-3");
    // Vec2 has no mul, so it has no minus either.
    does_not_build(&format!("{VEC2}r: -p;"));
}

#[test]
fn two_answers_with_different_fields_give_both() {
    let src = "\
A: { kind: \"a\", add: { left: _, right: _, value: { from_a: 1 } } };
B: { kind: \"b\", add: { left: _, right: _, value: { from_b: 2 } } };
r: A + B;
";
    shows(src, "r.from_a", "1");
    shows(src, "r.from_b", "2");
}

#[test]
fn two_answers_that_disagree_give_never() {
    let src = "\
C: { kind: \"c\", add: { left: _, right: _, value: { v: 1 } } };
D: { kind: \"d\", add: { left: _, right: _, value: { v: 2 } } };
r: C + D;
";
    fails(src, "r.v");
}

#[test]
fn sides_are_values_worked_out_where_the_operator_is_written() {
    // Not names looked up again inside `{ left: a, right: b }`: `left * right` is 12, not
    // a field that mentions itself.
    shows("left: 3;\nright: 4;\nv: left * right;", "v", "12");
}

// Comparisons

const VEQ: &str = "\
V: { x: Rational };
V: { eq: { left: _, right: _, value: match [left, right] {
    [a & V, b & V] => a.x == b.x,
    _              => NotMine,
} } };
V: { cmp: { left: _, right: _, value: match [left, right] {
    [a & V, b & V] => match a.x - b.x {
        < 0  => Less,
        > 0  => Greater,
        _    => Same,
    },
    _ => NotMine,
} } };
one: V & { x: 1 };
one_again: V & { x: 1 };
two: V & { x: 2 };
";

#[test]
fn eq_is_read_from_a_field() {
    shows(&format!("{VEQ}r: one == one_again;"), "r", "true");
    shows(&format!("{VEQ}r: one == two;"), "r", "false");
}

#[test]
fn not_equal_is_not_of_equal() {
    shows(&format!("{VEQ}r: one != two;"), "r", "true");
    shows(&format!("{VEQ}r: one != one_again;"), "r", "false");
}

#[test]
fn order_is_read_from_cmp() {
    let c = |e: &str, v: &str| shows(&format!("{VEQ}r: {e};"), "r", v);
    c("one < two", "true");
    c("one <= two", "true");
    c("one > two", "false");
    c("one >= two", "false");
    c("one < one_again", "false");
    c("one <= one_again", "true");
    c("one >= one_again", "true");
    c("two > one", "true");
}

#[test]
fn unordered_makes_all_four_false() {
    let src = "U: { cmp: { left: _, right: _, value: Unordered } };\nu: U;\n";
    for op in ["<", "<=", ">", ">="] {
        shows(&format!("{src}r: u {op} u;"), "r", "false");
    }
}

#[test]
fn float_that_is_not_a_number_is_unordered() {
    let src = "n: 0.float / 0.float;\n";
    for op in ["<", "<=", ">", ">="] {
        shows(&format!("{src}r: n {op} 1.float;"), "r", "false");
    }
}

#[test]
fn comparison_patterns_read_the_same_fields() {
    shows(
        &format!("{VEQ}r: match one {{ < two => 1, _ => 0 }};"),
        "r",
        "1",
    );
    shows(
        &format!("{VEQ}r: match one {{ == one_again => 1, _ => 0 }};"),
        "r",
        "1",
    );
    shows(
        &format!("{VEQ}r: match two {{ < one => 1, _ => 0 }};"),
        "r",
        "0",
    );
}

#[test]
fn values_that_have_eq_already() {
    shows("r: \"a\" == \"a\";", "r", "true");
    shows("r: \"a\" == \"b\";", "r", "false");
    shows("r: true == true;", "r", "true");
    shows("r: [1, 2] == [1, 2];", "r", "true");
    shows("r: [1, 2] == [1, 3];", "r", "false");
    shows("tag Leaf;\nr: Leaf == Leaf;", "r", "true");
    shows("r: Int32 == Int32;", "r", "true");
    shows("r: Int32 == Int8;", "r", "false");
}

#[test]
fn values_that_have_cmp_already() {
    shows("r: 1 < 2;", "r", "true");
    shows("r: \"a\" < \"b\";", "r", "true");
    shows("r: [1, 2] < [1, 3];", "r", "true");
    shows("r: true >= true;", "r", "true");
}

#[test]
fn tags_have_no_order() {
    does_not_build("tag Leaf;\nr: Leaf < Leaf;");
}

#[test]
fn structs_cannot_be_compared_until_one_says_how() {
    does_not_build("r: { x: 1 } == { x: 1 };");
    does_not_build("a: { x: 1 };\nb: { x: 2 };\nr: a < b;");
}

#[test]
fn by_fields_compares_field_by_field() {
    let p = "Point: { ..by_fields, x: Int32, y: Int32 };\n\
             a: Point & { x: 1, y: 5 };\nb: Point & { x: 2, y: 0 };\nc: Point & { x: 1, y: 5 };\n";
    shows(&format!("{p}r: a == c;"), "r", "true");
    shows(&format!("{p}r: a == b;"), "r", "false");
    shows(&format!("{p}r: a < b;"), "r", "true");
    shows(&format!("{p}r: b > a;"), "r", "true");
}

#[test]
fn and_or_not_are_for_bools() {
    fails("r: 1 and true;", "r");
    fails("r: not 3;", "r");
}

#[test]
fn a_single_arm_operator_implementation_is_partial() {
    let src = VEC2.replace("    _                    => NotMine,\n", "");
    shows(&src, "q.x", "2");
    shows(&src, "q.y", "4");
    fails(&format!("{src} bad: p + 1;"), "bad");
    fails(
        &format!("{src} bad: (p.add & {{ left: p, right: 1 }}).value;"),
        "bad",
    );
}

#[test]
fn an_empty_operator_implementation_does_not_fall_back_to_the_other_side() {
    let src = VEC2.replace("    _                    => NotMine,\n", "");
    let src =
        format!("{src} Other: {{ add: {{ left: _, right: _, value: 42 }} }}; bad: p + Other;");
    fails(&src, "bad");
}
