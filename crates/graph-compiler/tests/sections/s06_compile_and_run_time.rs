//! Book section 6, "Compile time and run time": what is worked out when compiling, sets, one of several, `graph`, names in arms.
//!
//! One test per claim the book makes about what a program gives or that it does not build;
//! a test of something not built yet is ignored with the feature it waits for, and one that
//! depends on an open question names it (`OPEN_QUESTIONS.md`).

use crate::s03_narrowing::{POINT, SHAPE};
use crate::s05_match::{HALF, SHAPES};
use crate::support::*;

// ---------------------------------------------------------------------------------------
// 6. Compile time and run time
// ---------------------------------------------------------------------------------------

#[test]
#[ignore = "OPEN_QUESTIONS #1"]
fn scaled_waits_for_r_and_k() {
    holds(
        &format!(
            "{SHAPE}scaled: {{ r: FloatRect, k: F64, area: r.area * k }};\n\
             ok: (scaled: {{ r: my_box, k: 2f64 }}).area == 6;"
        ),
        "ok",
    );
}

#[test]
fn name_nobody_reads_may_not_describe_no_value() {
    // `stuck` describes no value (section 8): it does not build, though nothing reads it
    does_not_build("stuck: { n: n - 1 };\nv: 1;");
}

const CLAMP_WIDE: &str = "clamp: { n: Int32, value: Int8: n };\n";
const CLAMP: &str = "\
clamp: { n: Int32, value: Int8: match n {
    m: Int8 => m,
    > 127    => 127,
    _        => -128,
} };
";

#[test]
fn wide_value_does_not_fit_narrower_set() {
    shows(
        &format!("{CLAMP_WIDE}x: (clamp: {{ n: 5 }}).value;"),
        "x",
        "5",
    );
    fails(
        &format!("{CLAMP_WIDE}x: (clamp: {{ n: 300 }}).value;"),
        "x",
    );
}

#[test]
fn clamp_with_match() {
    shows(&format!("{CLAMP}x: (clamp: {{ n: 5 }}).value;"), "x", "5");
    shows(
        &format!("{CLAMP}x: (clamp: {{ n: 300 }}).value;"),
        "x",
        "127",
    );
    shows(
        &format!("{CLAMP}x: (clamp: {{ n: -1000 }}).value;"),
        "x",
        "-128",
    );
}

#[test]
fn sum_of_two_int32s_is_an_int() {
    let src = "s: { a: Int32, b: Int32, c: a + b };\nx: (s: { a: 2147483647, b: 1 }).c;\n";
    shows(src, "x", "2147483648");
    fails(&format!("{src}y: Int32: x;"), "y");
}

const CELSIUS: &str = "\
Celsius: F64: >= -273.15;
warmer:  { t: Celsius, by: F64, total: t + by, value: Celsius: match total {
    fine: Celsius => fine,
    _            => t,
} };
";

#[test]
fn set_with_a_bound() {
    holds(
        &format!("{CELSIUS}ok: (warmer: {{ t: 20f64, by: 5f64 }}).value == 25;"),
        "ok",
    );
    holds(
        &format!("{CELSIUS}ok: (warmer: {{ t: -270f64, by: -10f64 }}).value == -270;"),
        "ok",
    );
    fails(&format!("{CELSIUS}x: Celsius: -300f64;"), "x");
}

const STEP: &str = "\
Inc:  { kind: \"inc\", x: Int32, result: x + 1 };
Dbl:  { kind: \"dbl\", x: Int32, result: x * 2 };
Step: Inc | Dbl;
run:  { step: Step, out: step.result };
";

#[test]
fn one_of_several_structs() {
    shows(
        &format!("{STEP}x: (run: {{ step: Inc: {{ x: 3 }} }}).out;"),
        "x",
        "4",
    );
    shows(
        &format!("{STEP}x: (run: {{ step: Dbl: {{ x: 3 }} }}).out;"),
        "x",
        "6",
    );
}

#[test]
fn alternatives_with_a_differing_field_are_never_both() {
    fails(&format!("{STEP}x: Inc: Dbl: {{ x: 3 }};"), "x");
}

#[test]
fn narrowing_never_throws_a_field_away() {
    shows(
        &format!("{POINT}t: {{ x: 1, y: 2, z: 3 }};\nu: Point: t;"),
        "u.z",
        "3",
    );
}

#[test]
fn type_is_not_a_field_the_compiler_gives() {
    // no field is magic but `fields` (OPEN_QUESTIONS 68): a number has no `type`
    fails("a: 3;\nt: a.type;", "t");
}

#[test]
fn type_is_a_field_like_any_other() {
    // a struct may have a field called `type`, worked out like any other, and no rule
    // says what it is (DESIGN_TYPES §5)
    let src = "Whole: { value: Rational, type: value.floor == value };\nw: Whole: { value: 3 };\nh: Whole: { value: 3.5 };";
    shows(src, "w.type", "true");
    shows(src, "w.value", "3");
    shows(src, "h.type", "false");
}

/// No field is the compiler's (OPEN_QUESTIONS 131): a struct may write `graph` as any other
/// name, and one that does not write it has none.
#[test]
fn no_field_tells_how_a_value_is_worked_out() {
    let trip = "trip:  { km: F64, hours: F64, speed: km / hours };\n";
    fails(&format!("{trip}steps: trip.graph;"), "steps");
    shows("box: { graph: 3 };\nv: box.graph;", "v", "3");
}

// Rust's rule for bare names in arms (a design decision of 2026-11-20; the book's sections 4
// and 5 are being updated to say it): a bare name in an arm that means a name of the top
// level (a statement of the file, a tag, a set of the language or library) is that name's
// set, and the arm is a test. Any other bare name makes a new name that fits anything.

#[test]
fn bare_struct_name_in_an_arm_is_a_test() {
    holds(
        &format!(
            "{SHAPES}c: Circle: {{ r: 1f64 }};\n\
             kind: match c {{ Circle => \"circle\", Square => \"square\" }};\n\
             ok: kind == \"circle\";"
        ),
        "ok",
    );
}

#[test]
fn bare_tag_name_in_an_arm_is_a_test() {
    shows(
        &format!("{HALF}x: match (half: {{ n: 7 }}).value {{ Odd => 0, h => h }};"),
        "x",
        "0",
    );
    shows(
        &format!("{HALF}x: match (half: {{ n: 8 }}).value {{ Odd => 0, h => h }};"),
        "x",
        "4",
    );
}

#[test]
fn bare_name_of_a_known_value_tests_equality() {
    let src = "limit: 10;\n";
    shows(
        &format!("{src}x: match 10 {{ limit => 1, _ => 0 }};"),
        "x",
        "1",
    );
    shows(
        &format!("{src}x: match 3 {{ limit => 1, _ => 0 }};"),
        "x",
        "0",
    );
}

#[test]
fn bare_set_name_of_the_language_is_a_test() {
    let src = "s: { n: Int32, v: match n { Int8 => 1, _ => 0 } };\n";
    shows(&format!("{src}x: (s: {{ n: 5 }}).v;"), "x", "1");
    shows(&format!("{src}x: (s: {{ n: 500 }}).v;"), "x", "0");
}

#[test]
fn a_misspelt_bare_name_in_an_arm_is_a_catch_all() {
    // `limt` is misspelt: it names nothing, so it is a new name and fits anything
    shows("limit: 10;\nx: match 3 { limt => limt + 1 };", "x", "4");
    // and, as a name that fits anything, it takes every value: the arm after it is never taken
    shows("limit: 10;\nx: match 3 { limt => 1, _ => 0 };", "x", "1");
}

#[test]
fn bare_name_of_a_field_around_the_arm_is_read() {
    // `n` is a field of the struct around the arm: something says something about it, so the
    // arm tests against it (section 4, "Taking apart")
    shows(
        "n: 99;\ns: { n: Int32, v: match 5 { n => 1, _ => 0 } };\nx: (s: { n: 5 }).v;",
        "x",
        "1",
    );
    shows(
        "n: 99;\ns: { n: Int32, v: match 5 { n => 1, _ => 0 } };\nx: (s: { n: 1 }).v;",
        "x",
        "0",
    );
    // a name nothing says anything about is new, and names the part
    shows("s: { n: Int32, v: match 5 { m => m } };\nx: (s: { n: 1 }).v;", "x", "5");
}
