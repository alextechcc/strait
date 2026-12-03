//! Conformance tests for the book's page Operators and their families
//! (`book/src/operators/families.md`; OPEN_QUESTIONS 73): the sets of everything that has an
//! operator (`Addable` … `Negatable` … `Comparable`: what a value in one is), the families
//! of laws (`AddMonoid`, `Ring`, `Field`, … the names of mathematics), and `law` and
//! `holds`, which try the laws on known values. All of it is written in `prelude.graph`; the compiler provides none of it.

use crate::support::*;

/// A vector with `+`, `-`, a minus sign, a number times it, and `==` by its fields: rules
/// of the prelude's operator tables.
const VEC2: &str = "\
Vec2: { x: Rational, y: Rational };
Vec2Pair: { left: Vec2, right: Vec2 };
operators.eq[pair: Vec2Pair]: equal_by_fields[pair];
operators.add[pair: Vec2Pair]: Vec2: { x: pair.left.x + pair.right.x, y: pair.left.y + pair.right.y };
operators.sub[pair: Vec2Pair]: Vec2: { x: pair.left.x - pair.right.x, y: pair.left.y - pair.right.y };
operators.neg[one: { right: Vec2 }]: Vec2: { x: -one.right.x, y: -one.right.y };
operators.mul[pair: { left: Rational, right: Vec2 }]: Vec2: { x: pair.left * pair.right.x, y: pair.left * pair.right.y };
operators.mul[pair: { left: Vec2, right: Rational }]: Vec2: { x: pair.right * pair.left.x, y: pair.right * pair.left.y };
p: Vec2: { x: 1, y: 2 };
";

/// `VEC2` as a structure, in the family `family`.
fn vectors(family: &str) -> String {
    format!(
        "{VEC2}vectors: {family}: {{
    has:     {{ x: _, value: x is Vec2 }},
    zero:    Vec2: {{ x: 0, y: 0 }},
    scalars: rationals,
    samples: [Vec2: {{ x: 1, y: 2 }}, Vec2: {{ x: -3, y: 0.5 }}, Vec2: {{ x: 0, y: 0 }}],
}};
"
    )
}

// ---------------------------------------------------------------- one operator each

#[test]
fn a_number_is_in_every_operator_set() {
    let all = "Addable: Subtractable: Multipliable: Dividable: Modular: Negatable: Equatable: Comparable";
    holds(&format!("ok: 3 is ({all});"), "ok");
    holds(&format!("ok: 2.5 is ({all});"), "ok");
    // a float has the operators too: it is the laws it does not keep
    holds(&format!("ok: 2.5f64 is ({all});"), "ok");
    holds(&format!("ok: 2.5f32 is ({all});"), "ok");
}

#[test]
fn a_text_a_bool_and_a_list_compare_and_do_not_add() {
    for v in ["\"a\"", "true", "[1, 2]"] {
        holds(&format!("ok: {v} is (Equatable: Comparable);"), "ok");
        for set in ["Addable", "Subtractable", "Multipliable", "Dividable", "Modular", "Negatable"] {
            shows(&format!("ok: {v} is {set};"), "ok", "false");
        }
    }
}

#[test]
fn a_struct_is_in_the_sets_of_the_operators_whose_rules_are_about_it() {
    holds(&format!("{VEC2}ok: p is (Addable: Subtractable: Negatable: Equatable);"), "ok");
    // `*` is about a number and a vector, not two vectors; no rule of `cmp` is about it
    shows(&format!("{VEC2}ok: p is Multipliable;"), "ok", "false");
    shows(&format!("{VEC2}ok: p is Comparable;"), "ok", "false");
    shows(&format!("{VEC2}ok: p is Dividable;"), "ok", "false");
    shows(&format!("{VEC2}ok: p is Modular;"), "ok", "false");
    // the set of all such vectors is in them too
    holds(&format!("{VEC2}ok: Vec2 is Addable;"), "ok");
    // no rule is about a struct until a program writes one; an id has `==` and no order
    shows("ok: ({ x: 1 }) is Equatable;", "ok", "false");
    shows("ok: ({ x: 1 }) is Comparable;", "ok", "false");
    shows("ok: None is Equatable;", "ok", "true");
    shows("ok: None is Comparable;", "ok", "false");
}

#[test]
fn the_tables_answer_the_prelude_values_as_the_language_does() {
    shows("r: operators.mul[{ left: 2, right: 3 }];", "r", "6");
    shows("r: operators.eq[{ left: \"a\", right: \"a\" }];", "r", "true");
    shows("r: operators.cmp[{ left: 1, right: 2 }];", "r", "Less");
    shows("r: operators.add[{ left: 0.5f64, right: 1 }];", "r", "1.5f64");
    shows("r: operators.add[{ left: \"a\", right: \"b\" }];", "r", "None");
}

#[test]
fn an_operator_on_any_value_of_a_family_is_not_built_yet() {
    // not built yet: an operator on any value of a family (the compiler does not see which
    // rules are about every value of it, TODO "Question 139: what is left")
    does_not_build("double: { x: Addable, value: x + x };");
    // nor on any value at all: some pair no rule is about
    does_not_build("double: { x: _, value: x + x };");
}

#[test]
fn a_minus_sign_reads_neg() {
    shows(&format!("{VEC2}r: (-p).x;"), "r", "-1");
    shows(&format!("{VEC2}r: operators.neg[{{ right: p }}].y;"), "r", "-2");
    // the prelude's rule for a number is the language's own
    shows("x: 5;\nr: -x;", "r", "-5");
    shows("r: operators.neg[{ right: 3 }];", "r", "-3");
    shows("r: -(2.5f64);", "r", "-2.5f64");
    // no rule of `neg` is about a struct until one is written, whatever `mul` says
    let scaled = "S: { n: Rational };
operators.mul[pair: { left: S, right: Rational }]: S: { n: pair.left.n * pair.right };
s: S: { n: 2 };
";
    shows(&format!("{scaled}r: (s * -1).n;"), "r", "-2");
    fails(&format!("{scaled}r: -s;"), "r");
    fails("r: -\"a\";", "r");
}

// ---------------------------------------------------------------- laws

#[test]
fn a_law_is_tried_on_three_values() {
    let l = |name: &str, a: &str, b: &str, c: &str| {
        format!("r: (law: {{ name: \"{name}\", over: rationals, a: {a}, b: {b}, c: {c} }}).value;")
    };
    holds(&l("add_commutative", "1", "2", "0"), "r");
    holds(&l("add_associative", "1", "2", "3"), "r");
    holds(&l("distributive", "2", "3", "-4.5"), "r");
    holds(&l("div_inverse", "7", "2", "0"), "r");
    // asked only where the right side is not zero
    holds(&l("div_inverse", "7", "0", "0"), "r");
    shows(&l("add_associative", "0.1f64", "0.2f64", "0.3f64"), "r", "false");
    // a name that is no law does not hold
    shows(&l("add_asociative", "1", "2", "3"), "r", "false");
}

#[test]
fn the_sets_of_the_prelude_keep_the_laws_of_their_families() {
    for s in ["rationals", "integers", "naturals", "bools", "texts"] {
        holds(&format!("ok: (holds: {{ structure: {s} }}).value;"), "ok");
        shows(&format!("r: (holds: {{ structure: {s} }}).broken;"), "r", "[]");
    }
}

#[test]
fn a_family_is_the_laws_of_the_families_it_is_built_from() {
    let names = |s: &str| value(&format!("r: (data: {{ struct: {s}.laws }}).names;"), "r");
    assert_eq!(
        names("AddMonoid"),
        r#"["add_associative", "add_closed", "add_identity", "eq_reflexive", "eq_symmetric", "eq_transitive"]"#
    );
    assert_eq!(names("TotalOrder").matches("le_").count(), 4);
    // a ring is a semiring and an abelian group: it has every law of both
    let has = |s: &str, law: &str| value(&format!("r: [k for (k: \"{law}\"): _ in {s}.laws].len;"), "r");
    for law in ["neg_inverse", "add_commutative", "distributive", "mul_identity"] {
        assert_eq!(has("Ring", law), "1", "{law}");
    }
    assert_eq!(has("Ring", "mul_commutative"), "0");
    assert_eq!(has("Field", "mul_commutative"), "1");
    assert_eq!(has("OrderedField", "le_total"), "1");
    assert_eq!(has("VectorSpace", "scale_identity"), "1");
}

#[test]
fn what_a_set_is_not_is_the_laws_it_breaks() {
    // 1 / 2 is not whole
    shows("r: (holds: { structure: Field: { ..integers } }).broken;", "r", r#"["div_closed"]"#);
    shows(
        "r: (holds: { structure: Field: { ..integers } }).failures[0];",
        "r",
        r#"["div_closed", -7, 2, -7]"#,
    );
    // -2 and 2 - 7 are below 0
    shows(
        "r: (holds: { structure: Ring: { ..naturals } }).broken;",
        "r",
        r#"["neg_closed", "sub_closed"]"#,
    );
    // a text has no `add` at all: that is not a broken law, the program does not build
    fails("r: (holds: { structure: AddMonoid: { ..texts, zero: \"\" } }).value;", "r");
}

#[test]
fn a_float_is_in_no_family() {
    let floats = "floats: OrderedField: {
    has: { x: _, value: x is F64 }, zero: 0f64, one: 1f64,
    samples: [0.1f64, 0.2f64, 0.3f64],
};\n";
    shows(
        &format!("{floats}r: (holds: {{ structure: floats }}).broken;"),
        "r",
        r#"["add_associative", "distributive", "mul_associative"]"#,
    );
    // the float that is not a number is not equal to itself
    let nan = "nan: 0f64 / 0f64;
floats: Equivalence: { has: { x: _, value: x is F64 }, samples: [nan, 1f64] };\n";
    shows(&format!("{nan}r: (holds: {{ structure: floats }}).broken;"), "r", r#"["eq_reflexive"]"#);
}

#[test]
fn a_sized_set_is_in_no_family() {
    // arithmetic is exact: the sum of two Int32s may be outside Int32
    let src = "int32s: Ring: {
    has: { x: _, value: x is Int32 }, zero: 0, one: 1,
    samples: [2147483647, 1, 0],
};\n";
    shows(
        &format!("{src}r: (holds: {{ structure: int32s }}).broken;"),
        "r",
        r#"["add_closed", "mul_closed"]"#,
    );
}

// ---------------------------------------------------------------- a type of the program's

#[test]
fn a_struct_of_the_program_joins_a_family() {
    let src = vectors("AbelianGroup");
    holds(&format!("{src}ok: (holds: {{ structure: vectors }}).value;"), "ok");
    // and the laws can be part of the program
    builds(&format!("{src}lawful: true: (holds: {{ structure: vectors }}).value;"));
}

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    use super::*;

    #[test]
    #[ignore = "slow: the full tier"]
    fn vectors_are_a_vector_space_over_the_exact_numbers() {
        let _alone = crate::support::alone();
        let src = vectors("VectorSpace");
        shows(&format!("{src}r: (holds: {{ structure: vectors }}).broken;"), "r", "[]");
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn lengths_are_a_vector_space_over_the_exact_numbers() {
        let _alone = crate::support::alone();
        let src = format!(
            "{}{EXACT}lengths: VectorSpace: {{
    has:     {{ x: _, value: x is Length }},
    zero:    Metres: {{ amount: 0 }},
    scalars: rationals,
    samples: [
        Metres: {{ amount: 3 }},
        Kilometres: {{ amount: 1.5 }},
        Metres: {{ amount: -20 }},
    ],
}};
",
            units()
        );
        shows(&format!("{src}r: (holds: {{ structure: lengths }}).broken;"), "r", "[]");
    }
}

#[test]
fn a_broken_law_is_found_and_may_stop_the_program() {
    // `sub` forgot its minus sign on `y`
    let src = vectors("AbelianGroup").replace("y: pair.left.y - pair.right.y", "y: pair.left.y + pair.right.y");
    shows(
        &format!("{src}r: (holds: {{ structure: vectors }}).broken;"),
        "r",
        r#"["sub_adds_opposite"]"#,
    );
    does_not_build(&format!("{src}lawful: true: (holds: {{ structure: vectors }}).value;"));
}

// ---------------------------------------------------------------- quantities

/// An exact `==` for quantities, which have none of their own (book: units, The operators).
const EXACT: &str = "\
operators.eq[pair: { left: Quantity, right: Quantity }]: (pair.left - pair.right).amount == 0;
";

#[test]
fn a_quantity_is_in_the_sets_of_its_operators() {
    let u = units();
    holds(&format!("{u}ok: (Metres: {{ amount: 3 }}) is (Addable: Subtractable: Multipliable: Dividable: Negatable: Comparable);"), "ok");
    // a unit with an offset multiplies by nothing but a number
    shows(&format!("{u}ok: (DegreesC: {{ amount: 3 }}) is Multipliable;"), "ok", "false");
    shows(&format!("{u}ok: (Metres: {{ amount: 3 }}) is Equatable;"), "ok", "false");
    shows(&format!("{u}ok: (Metres: {{ amount: 3 }}) is Modular;"), "ok", "false");
}

#[test]
fn temperatures_in_units_with_an_offset_are_not_a_group() {
    // adding brings the right side into the left side's unit, offset included
    let src = format!(
        "{}{EXACT}temperatures: AbelianGroup: {{
    has:     {{ x: _, value: x is Temperature }},
    zero:    DegreesC: {{ amount: 0 }},
    samples: [DegreesC: {{ amount: 20 }}, Quantity: {{ unit: kelvin, amount: 5 }}],
}};
",
        units()
    );
    shows(
        &format!("{src}r: (holds: {{ structure: temperatures }}).broken;"),
        "r",
        r#"["add_associative", "add_commutative", "add_identity", "neg_inverse", "sub_adds_opposite"]"#,
    );
}
