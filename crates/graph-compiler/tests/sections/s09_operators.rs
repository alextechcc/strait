//! Conformance tests for the book's chapter Operators (`book/src/operators`, old section 9):
//! each operator is the member of a table of the prelude at the pair of its sides
//! (`operators.add` … `operators.cmp`; OPEN_QUESTIONS 139, option C), a program adds rules to
//! a table for the pairs of its sets, two rules about one pair meet, and a pair no rule is about
//! does not build. Comparing structs by their fields: `equal_by_fields`, `ordered_by_fields`.
//!
//! One test per claim the book makes about what a program gives or that it does not build.

use crate::support::*;

const VEC2: &str = "\
Vec2: { x: Rational, y: Rational };
operators.add: {
    pair: Vec2: { x: pair.left.x + pair.right.x, y: pair.left.y + pair.right.y }
    for pair in { left: Vec2, right: Vec2 }
};

p: Vec2: { x: 1, y: 2 };
q: p + p;
";

#[test]
fn a_rule_of_the_table_gives_a_struct_its_plus() {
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
fn an_operator_is_the_member_of_its_table_at_the_pair() {
    shows(
        &format!("{VEC2}r: operators.add[{{ left: p, right: p }}];"),
        "r.y",
        "4",
    );
    shows("r: operators.mul[{ left: 2, right: 3 }];", "r", "6");
    shows("x: 5;\nr: operators.neg[{ of: x }];", "r", "-5");
}

#[test]
fn a_pair_no_rule_is_about_does_not_build() {
    // the rule is about two `Vec2`s, the prelude's about two numbers
    fails(&format!("{VEC2}r: p + 1;"), "r");
    fails(&format!("{VEC2}r: 1 + p;"), "r");
}

#[test]
fn read_as_a_member_a_pair_no_rule_is_about_is_none() {
    shows(&format!("{VEC2}r: operators.add[{{ left: p, right: 1 }}];"), "r", "None");
    shows("r: operators.add[{ left: \"a\", right: \"b\" }];", "r", "None");
    shows(&format!("{VEC2}r: operators.add[{{ left: p, right: 1 }}] ?? 0;"), "r", "0");
}

#[test]
fn a_struct_no_rule_is_about_cannot_be_added() {
    does_not_build("s: { a: 1 };\nt: s + s;");
    does_not_build("s: { a: 1 };\nt: s * 2;");
    does_not_build("s: { a: 1 };\nt: 2 * s;");
}

#[test]
fn a_struct_with_a_rule_for_add_has_none_for_mul() {
    does_not_build(&format!("{VEC2}r: p * p;"));
}

#[test]
fn a_number_on_either_side_is_a_rule_of_its_own() {
    let src = "\
V: { x: Rational };
operators.mul: { pair: V: { x: pair.left.x * pair.right } for pair in { left: V, right: Number | F64 } };
operators.mul: { pair: V: { x: pair.right.x * pair.left } for pair in { left: Number | F64, right: V } };
v: V: { x: 3 };
";
    shows(&format!("{src}r: v * 2;"), "r.x", "6");
    shows(&format!("{src}r: 2 * v;"), "r.x", "6");
}

#[test]
fn a_number_over_a_struct_is_a_rule_too() {
    // the left side is a number: nothing is written in the numbers
    let src = "\
V: { x: Rational };
operators.div: { pair: V: { x: pair.left / pair.right.x } for pair in { left: Number, right: V } };
v: V: { x: 4 };
";
    shows(&format!("{src}r: 1 / v;"), "r.x", "0.25");
}

#[test]
fn minus_before_a_value_reads_neg_at_it() {
    shows("x: 5;\ny: -x;", "y", "-5");
    let src = "\
V: { x: Rational };
operators.neg: { one: V: { x: -one.of.x } for one in { of: V } };
v: V: { x: 3 };
w: -v;
";
    shows(src, "w.x", "-3");
    // no rule of `neg` is about a Vec2, so it has no minus
    does_not_build(&format!("{VEC2}r: -p;"));
}

#[test]
fn two_rules_about_one_pair_meet() {
    // both answer, so the answer is in both: two different answers have no value
    let src = "\
C: { kind: \"c\" };
operators.add: { pair: { v: 1 } for pair in { left: C, right: C } };
operators.add: { pair: { v: 2 } for pair in { left: C, right: C } };
c: C;
r: c + c;
";
    fails(src, "r");
    // two answers that agree, or say different fields, are one answer with both
    let src = "\
C: { kind: \"c\" };
operators.add: { pair: { from_a: 1 } for pair in { left: C, right: C } };
operators.add: { pair: { from_b: 2 } for pair in { left: C, right: C } };
c: C;
r: c + c;
";
    shows(src, "r.from_a", "1");
    shows(src, "r.from_b", "2");
}

#[test]
fn a_rule_a_program_adds_about_two_numbers_meets_the_languages_answer() {
    // the prelude's rule for two numbers is the arithmetic itself; another rule about a pair
    // of numbers answers too, and must agree
    shows(
        "operators.add: { pair: 2 for pair in { left: 1, right: 1 } };\nr: 1 + 1;",
        "r",
        "2",
    );
    fails(
        "operators.add: { pair: 3 for pair in { left: 1, right: 1 } };\nr: 1 + 1;",
        "r",
    );
    // a pair the rule is not about is the language's alone
    shows(
        "operators.add: { pair: 3 for pair in { left: 1, right: 1 } };\nr: 2 + 2;",
        "r",
        "4",
    );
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
operators.eq: { pair: pair.left.x == pair.right.x for pair in { left: V, right: V } };
operators.cmp: {
    pair: match pair.left.x - pair.right.x {
        < 0  => Less,
        > 0  => Greater,
        _    => Same,
    }
    for pair in { left: V, right: V }
};
one: V: { x: 1 };
one_again: V: { x: 1 };
two: V: { x: 2 };
";

#[test]
fn eq_is_read_from_its_table() {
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
    let src = "U: { kind: \"u\" };\noperators.cmp: { pair: Unordered for pair in { left: U, right: U } };\nu: U;\n";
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
fn comparison_patterns_read_the_same_tables() {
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
fn values_the_prelude_compares_already() {
    shows("r: \"a\" == \"a\";", "r", "true");
    shows("r: \"a\" == \"b\";", "r", "false");
    shows("r: true == true;", "r", "true");
    shows("r: [1, 2] == [1, 2];", "r", "true");
    shows("r: [1, 2] == [1, 3];", "r", "false");
    shows("Leaf: id;\nr: Leaf == Leaf;", "r", "true");
    shows("r: Int32 == Int32;", "r", "true");
    shows("r: Int32 == Int8;", "r", "false");
    // an id is equal only to itself, beside anything
    shows("r: ({ x: 1 }) == None;", "r", "false");
}

#[test]
fn values_the_prelude_orders_already() {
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
fn structs_cannot_be_compared_until_a_rule_says_how() {
    does_not_build("r: { x: 1 } == { x: 1 };");
    does_not_build("a: { x: 1 };\nb: { x: 2 };\nr: a < b;");
}

#[test]
fn ordered_by_fields_compares_field_by_field() {
    let p = "Point: { x: Int32, y: Int32 };\n\
             operators.eq: { pair: equal_by_fields[pair] for pair in { left: Point, right: Point } };\n\
             operators.cmp: { pair: ordered_by_fields[pair] for pair in { left: Point, right: Point } };\n\
             a: Point: { x: 1, y: 5 };\nb: Point: { x: 2, y: 0 };\nc: Point: { x: 1, y: 5 };\n";
    shows(&format!("{p}r: a == c;"), "r", "true");
    shows(&format!("{p}r: a == b;"), "r", "false");
    shows(&format!("{p}r: a < b;"), "r", "true");
    shows(&format!("{p}r: b > a;"), "r", "true");
}

// `==` compares a list written out with the library's shapes as the list it is. A struct
// with fields called `first`, `rest` and `len` is no list (only `Empty` and `Cons` make one):
// it compares by the rules about it, and none is until a rule says how.
#[test]
fn a_struct_with_fields_called_first_rest_and_len_compares_as_a_struct() {
    let p = "P: { first: Int32, rest: Int32, len: Int32 };\n\
             operators.eq: { pair: equal_by_fields[pair] for pair in { left: P, right: P } };\n\
             operators.cmp: { pair: ordered_by_fields[pair] for pair in { left: P, right: P } };\n\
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
fn a_rules_keys_say_which_pairs_it_knows() {
    // no `_ => never`: the rule is about two `Vec2`s, and its owner has every value it had
    shows(VEC2, "q.x", "2");
    shows(&format!("{VEC2} r: p.x;"), "r", "1");
}

#[test]
fn a_pair_no_rule_is_about_names_the_table_and_the_pair() {
    let e = match source(&format!("{VEC2}bad: p + 1;")).evaluate() {
        Ok(p) => p.show("bad").expect_err("no value"),
        Err(e) => e,
    };
    assert_eq!(e.code, "E-NEVER");
    assert_eq!(e.message, "`bad` has no value: `operators.add` has no rule for [Vec2, 1]");
    // the rule's key, which the program never named, is not named
    assert!(!e.message.contains("`pair`"), "{}", e.message);
}

#[test]
fn a_rule_written_later_is_about_the_pairs_it_names() {
    // `Vec2` knows nothing of `Scale`; a rule about `[Vec2, Scale]` gives `p * s`
    let src = format!(
        "{VEC2}operators.mul: {{ pair: pair.left.x * pair.right.x + pair.left.y * pair.right.y for pair in {{ left: Vec2, right: Vec2 }} }};
Scale: {{ k: Rational }};
operators.mul: {{ pair: Vec2: {{ x: pair.left.x * pair.right.k, y: pair.left.y * pair.right.k }} for pair in {{ left: Vec2, right: Scale }} }};
s: Scale: {{ k: 3 }};
r: p * s;"
    );
    shows(&src, "r.y", "6");
    shows(&format!("{src}\nd: p * p;"), "d", "5");
    // no rule is about `[Scale, Vec2]`
    let e = source(&format!("{src}\nbad: s * p;"))
        .evaluate()
        .err()
        .expect("does not build");
    assert!(
        e.message.contains("`operators.mul` has no rule for [Scale, Vec2]"),
        "{}",
        e.message
    );
}

#[test]
fn a_field_named_as_an_operator_is_data() {
    // values have no operator fields: a field `add` is a field like any other, and `+`
    // does not read it
    shows("s: { add: 3 };\nr: s.add;", "r", "3");
    does_not_build("A: { add: { left: _, right: _, value: 1 } };\na: A;\nr: a + a;");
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
