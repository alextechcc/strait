//! Conformance tests for the book's chapter Operators (`book/src/operators`, old section 9): operators and comparisons read from
//! fields (`add` `sub` `mul` `div` `rem`, `eq`, `cmp`), the two sides put together with `|`, and
//! `EqualByFields` and `OrderedByFields`.
//!
//! One test per claim the book makes about what a program gives or that it does not build.
//! Nothing is built yet, so every test is ignored with the feature it waits for; a test
//! that depends on an open question names it (`OPEN_QUESTIONS.md`).

use crate::support::*;

const VEC2: &str = "\
Vec2: { x: Rational, y: Rational };
Vec2: { add: { left: _, right: _, value: match [left, right] {
    [a: Vec2, b: Vec2] => Vec2: { x: a.x + b.x, y: a.y + b.y },
    _                    => never,
} } };

p: Vec2: { x: 1, y: 2 };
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
        &format!("{VEC2}ok: match q {{ _: Vec2 => true, _ => false }};"),
        "ok",
    );
    shows(&format!("{VEC2}r: q + p;"), "r.x", "3");
}

#[test]
fn operator_is_the_field_read_with_left_and_right() {
    shows(
        &format!("{VEC2}r: (p.add: {{ left: p, right: p }}).value;"),
        "r.y",
        "4",
    );
}

#[test]
fn neither_side_answering_gives_never() {
    // Vec2's add has no value for a number, and a number's add knows only two numbers
    fails(&format!("{VEC2}r: p + 1;"), "r");
    fails(&format!("{VEC2}r: 1 + p;"), "r");
}

#[test]
fn a_side_has_no_value_for_the_pairs_it_does_not_know() {
    // its operator given the pair is an empty struct, so reading its `value` does not build
    fails(&format!("{VEC2}r: (p.add: {{ left: p, right: 1 }}).value;"), "r");
    fails(&format!("{VEC2}r: (2.mul: {{ left: 2, right: p }}).value;"), "r");
    // and as a part of `|`, it leaves nothing
    shows(
        &format!("{VEC2}r: ((p.add | q.add): {{ left: p, right: p }}).value;"),
        "r.x",
        "2",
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
fn a_number_has_no_value_for_a_struct_and_the_other_side_gives_the_result() {
    let src = "\
V: { x: Rational };
V: { mul: { left: _, right: _, value: match [left, right] {
    [a: V, n: Number | F64] => V: { x: a.x * n },
    [n: Number | F64, a: V] => V: { x: a.x * n },
    _                    => never,
} } };
v: V: { x: 3 };
";
    shows(&format!("{src}r: v * 2;"), "r.x", "6");
    shows(&format!("{src}r: 2 * v;"), "r.x", "6");
}

#[test]
fn minus_before_a_name_reads_neg() {
    // (OPEN_QUESTIONS 73: `-x` was `x * -1`; it now reads the field `neg`, as Rust's `Neg`)
    shows("x: 5;\ny: -x;", "y", "-5");
    let src = "\
V: { x: Rational };
V: { neg: { of: _, value: match of {
    a: V => V: { x: -a.x },
    _     => never,
} } };
v: V: { x: 3 };
w: -v;
";
    shows(src, "w.x", "-3");
    // Vec2 has no neg, so it has no minus.
    does_not_build(&format!("{VEC2}r: -p;"));
}

#[test]
fn two_different_answers_give_either() {
    // two different types both answer for one pair: the result is either answer (section 9)
    let src = "\
C: { kind: \"c\", add: { left: _, right: _, value: { v: 1 } } };
D: { kind: \"d\", add: { left: _, right: _, value: { v: 2 } } };
r: C + D;
";
    assert_eq!(type_of(src, "r"), "{ v: 1 } | { v: 2 }");
    // used as one value, it is an error that names both answers (section 6: every value
    // used when the program runs is one value)
    let e = program(src).show("r").err().expect("not one value");
    assert!(
        e.message.contains("both sides' `add` have a value")
            && e.message.contains("gives { v: 1 }")
            && e.message.contains("gives { v: 2 }"),
        "{e}"
    );
    // a field only one of them has cannot be read
    let src = "\
A: { kind: \"a\", add: { left: _, right: _, value: { from_a: 1 } } };
B: { kind: \"b\", add: { left: _, right: _, value: { from_b: 2 } } };
r: A + B;
";
    fails(src, "r.from_a");
}

#[test]
fn both_sides_with_the_same_operator_are_one_answer() {
    // `a.add | b.add` is one operator when both sides have the same one (section 1)
    shows(&format!("{VEC2}r: p + q;"), "r.x", "3");
    shows("r: 2 + 3;", "r", "5");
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
    [a: V, b: V] => a.x == b.x,
    _              => never,
} } };
V: { cmp: { left: _, right: _, value: match [left, right] {
    [a: V, b: V] => match a.x - b.x {
        < 0  => Less,
        > 0  => Greater,
        _    => Same,
    },
    _ => never,
} } };
one: V: { x: 1 };
one_again: V: { x: 1 };
two: V: { x: 2 };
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
    let src = "n: 0f64 / 0f64;\n";
    for op in ["<", "<=", ">", ">="] {
        shows(&format!("{src}r: n {op} 1f64;"), "r", "false");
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
    shows("Leaf: id;\nr: Leaf == Leaf;", "r", "true");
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
    does_not_build("Leaf: id;\nr: Leaf < Leaf;");
}

#[test]
fn structs_cannot_be_compared_until_one_says_how() {
    does_not_build("r: { x: 1 } == { x: 1 };");
    does_not_build("a: { x: 1 };\nb: { x: 2 };\nr: a < b;");
}

#[test]
fn ordered_by_fields_compares_field_by_field() {
    let p = "Point: OrderedByFields: { x: Int32, y: Int32 };\n\
             a: Point: { x: 1, y: 5 };\nb: Point: { x: 2, y: 0 };\nc: Point: { x: 1, y: 5 };\n";
    shows(&format!("{p}r: a == c;"), "r", "true");
    shows(&format!("{p}r: a == b;"), "r", "false");
    shows(&format!("{p}r: a < b;"), "r", "true");
    shows(&format!("{p}r: b > a;"), "r", "true");
}

// `==` compares a list written out with the library's shapes as the list it is. A struct
// with fields called `first`, `rest` and `len` is no list (only `Empty` and `Cons` make one):
// it compares by its own `eq`, and has none until it says how.
#[test]
fn a_struct_with_fields_called_first_rest_and_len_compares_as_a_struct() {
    let p = "P: OrderedByFields: { first: Int32, rest: Int32, len: Int32 };\n\
             a: P: { first: 1, rest: 2, len: 2 };\nb: P: { first: 1, rest: 3, len: 2 };\n";
    shows(&format!("{p}r: a == a;"), "r", "true");
    shows(&format!("{p}r: a != b;"), "r", "true");
    shows(&format!("{p}r: a < b;"), "r", "true");
    shows(&format!("{p}r: [a, b, a].is_unique;"), "r", "false");
    does_not_build("a: { first: 1, rest: [], len: 1 };\nr: a == [1];");
    shows("a: Cons: { first: 1, rest: [] };\nr: a == [1];", "r", "true");
}

#[test]
fn and_or_not_are_for_bools() {
    fails("r: 1 and true;", "r");
    fails("r: not 3;", "r");
}

#[test]
fn an_operator_must_say_what_happens_to_the_pairs_it_does_not_know() {
    // its `match` on `[left, right]` covers every pair, like any `match` (section 5)
    let src = VEC2.replace("    _                    => never,\n", "");
    let e = source(&src).evaluate().err().expect("does not build");
    assert_eq!(e.code, "E-MATCH");
}

#[test]
fn an_operator_that_ends_with_never_leaves_its_owner_a_value() {
    // the gap is in the pairs, not in `Vec2`
    shows(VEC2, "q.x", "2");
    shows(&format!("{VEC2} r: p.x;"), "r", "1");
}

#[test]
fn a_pair_no_side_has_a_value_for_names_the_pair_and_the_arms_reached() {
    let e = match source(&format!("{VEC2}bad: p + 1;")).evaluate() {
        Ok(p) => p.show("bad").expect_err("no value"),
        Err(e) => e,
    };
    assert_eq!(e.code, "E-NEVER");
    assert_eq!(e.message, "`bad` has no value: neither side's `add` has a value for [Vec2, 1]");
    assert_eq!(
        e.because,
        ["Vec2's `add` reaches `_ => never` on line 4", "a number's `add` knows only two numbers"]
    );
    // the operator's own field `value`, which the program never wrote, is not named
    assert!(!e.message.contains("field `value`"), "{}", e.message);
}

#[test]
fn a_side_with_no_value_leaves_the_answer_to_the_other_side() {
    // `_ => never` is "no value from me": another type may still answer the pair
    let src = format!(
        "{VEC2}Other: {{ add: {{ left: _, right: _, value: 42 }} }}; r: p + Other; s: Other + p;"
    );
    shows(&src, "r", "42");
    shows(&src, "s", "42");
}

#[test]
fn a_type_written_later_answers_from_its_own_side() {
    // `Vec2` knows nothing of `Scale`; `Scale` gives `p * s` from its side
    let src = format!(
        "{VEC2}Vec2: {{ mul: {{ left: _, right: _, value: match [left, right] {{ [a: Vec2, b: Vec2] => a.x * b.x + a.y * b.y, _ => never }} }} }};
Scale: {{ k: Rational, mul: {{ left: _, right: _, value: match [left, right] {{ [v: Vec2, s: Scale] => Vec2: {{ x: v.x * s.k, y: v.y * s.k }}, _ => never }} }} }};
s: Scale: {{ k: 3 }};
r: p * s;"
    );
    shows(&src, "r.y", "6");
    shows(&format!("{src}\nd: p * p;"), "d", "5");
    // no one knows `[Scale, Vec2]`
    let e = source(&format!("{src}\nbad: s * p;"))
        .evaluate()
        .err()
        .expect("does not build");
    assert!(
        e.message.contains("neither side's `mul` has a value for [Scale, Vec2]"),
        "{}",
        e.message
    );
}

#[test]
fn a_field_holding_a_struct_with_open_fields_is_empty_only_when_no_choice_gives_a_value() {
    // what an inner struct says about its own open fields narrows it, not its owner
    shows(
        "W: { v: Int32, scale_by: { k: Int32, value: Int8: k } }; r: (W: { v: 1 }).v;",
        "r",
        "1",
    );
    shows(
        "X: { v: Int32, scale_by: { k: Int32, k > 0: true, value: k } }; r: (X: { v: 1 }).v;",
        "r",
        "1",
    );
    shows(
        "Y: { v: Int32, mul: { left: _, right: Int32, value: Int8: right } }; r: (Y: { v: 1 }).v;",
        "r",
        "1",
    );
    // what it says about the owner's fields narrows the owner, whatever the field's name
    for name in ["add", "scale_by", "add2"] {
        let src = format!(
            "P: {{ x: Int32, {name}: {{ left: _, right: _, value: match x {{ > 0 => 42, _ => never }} }} }};"
        );
        fails(&format!("{src} r: (P: {{ x: -5 }}).x;"), "r");
        shows(&format!("{src} r: (P: {{ x: 5 }}).x;"), "r", "5");
    }
}
