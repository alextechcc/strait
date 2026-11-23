//! Book section 5, "Match": arms, arms over structs, failures as values, proving a field is there.
//!
//! One test per claim the book makes about what a program gives or that it does not build;
//! a test of something not built yet is ignored with the feature it waits for, and one that
//! depends on an open question names it (`OPEN_QUESTIONS.md`).

use crate::support::*;

/// The error `src` is refused with (its code and message), when it does not build.
fn refusal(src: &str) -> (String, String) {
    match source(src).evaluate() {
        Ok(_) => panic!("expected the program not to build\n--- program ---\n{src}"),
        Err(e) => (e.code.to_string(), e.message.clone()),
    }
}

// ---------------------------------------------------------------------------------------
// 5. Match
// ---------------------------------------------------------------------------------------

const SIGN: &str = "\
sign: { n: Int32, word: match n {
    0   => \"zero\",
    > 0 => \"positive\",
    _   => \"negative\",
} };
";

#[test]
fn match_picks_the_arm_that_fits() {
    holds(
        &format!("{SIGN}ok: (sign & {{ n: 0 }}).word == \"zero\";"),
        "ok",
    );
    holds(
        &format!("{SIGN}ok: (sign & {{ n: 5 }}).word == \"positive\";"),
        "ok",
    );
    holds(
        &format!("{SIGN}ok: (sign & {{ n: -5 }}).word == \"negative\";"),
        "ok",
    );
}

#[test]
fn match_of_a_known_value() {
    shows("x: match 7 { > 5 => 1, _ => 0 };", "x", "1");
}

#[test]
fn arm_order_does_not_matter() {
    shows("x: match 7 { _ => 0, > 5 => 1 };", "x", "1");
    shows("x: match 3 { > 5 => 1, < 5 => 2, _ => 0 };", "x", "2");
    shows("x: match 3 { < 5 => 2, _ => 0, > 5 => 1 };", "x", "2");
}

#[test]
fn value_fitting_two_arms_does_not_build() {
    does_not_build("x: match 5 { > 0 => 1, > 3 => 2, _ => 0 };");
}

#[test]
fn arms_that_may_overlap_do_not_build() {
    // The compiler cannot see that no Int32 fits both `> 0` and `> 3`.
    does_not_build("s: { n: Int32, w: match n { > 0 => 1, > 3 => 2, _ => 0 } };");
}

#[test]
fn at_most_one_arm_is_only_a_name() {
    does_not_build("x: match 3 { 3 => 1, a => 2, _ => 3 };");
}

#[test]
fn default_arm_taken_when_no_other_fits() {
    shows("x: match 2 { 3 => 1, _ => 0 };", "x", "0");
}

#[test]
fn in_the_default_arm_the_value_is_in_no_other_arm() {
    // In the arm `m`, `m` is known not to be a Str, so it is an Int32 and `m + 1` builds.
    let src = "t: { n: Int32 | Str, v: match n { _ & Str => 0, m => m + 1 } };\n";
    shows(&format!("{src}x: (t & {{ n: 4 }}).v;"), "x", "5");
    shows(&format!("{src}x: (t & {{ n: \"a\" }}).v;"), "x", "0");
}

#[test]
fn arms_must_cover_everything_the_value_is_known_to_be() {
    // refused at the `match`, naming what no arm covers
    let (code, msg) = refusal("sign: { n: Int32, word: match n { 0 => \"zero\", > 0 => \"positive\" } };");
    assert_eq!(code, "E-MATCH");
    assert!(msg.contains("no arm fits the values `< 0`"), "{msg}");
    let (code, msg) = refusal("s: { n: Int32, w: match n { > 0 => 1, < 0 => 2 } };");
    assert_eq!(code, "E-MATCH");
    assert!(msg.contains("no arm fits the value 0"), "{msg}");
    let (code, msg) = refusal("x: match 0 { > 0 => 1, < 0 => 2 };");
    assert_eq!(code, "E-MATCH");
    assert!(msg.contains("fits the value `0`"), "{msg}");
    does_not_build("f: { o: Int32 | None, value: match o { v & Int32 => v } };");
}

#[test]
fn a_known_value_needs_only_the_arm_it_fits() {
    shows("k: match 5 { > 0 => 1 };", "k", "1");
}

#[test]
fn values_are_left_out_only_by_saying_so() {
    // `_ => never`: those values have no struct (section 3)
    let src = "s: { n: Int32, w: match n { > 0 => 1, < 0 => 2, _ => never } };";
    builds(src);
    shows(&format!("{src} x: (s & {{ n: 3 }}).w;"), "x", "1");
    shows(&format!("{src} x: (s & {{ n: -3 }}).w;"), "x", "2");
    fails(&format!("{src} x: (s & {{ n: 0 }}).w;"), "x");
    // a narrower input
    shows(
        "s: { n: Int32 & > 0, w: match n { > 0 => 1 } }; x: (s & { n: 3 }).w;",
        "x",
        "1",
    );
}

#[test]
fn the_structs_conditions_count_as_known() {
    let src = "c: { n: Int32, n > 0: true, value: Int32 & match n { m & > 0 => m } };";
    builds(src);
    shows(&format!("{src} x: (c & {{ n: 4 }}).value;"), "x", "4");
    fails(&format!("{src} x: (c & {{ n: -4 }}).value;"), "x");
    builds("s: { n: Int32, n != 0: true, w: match n { > 0 => 1, < 0 => 2 } };");
}

#[test]
fn a_gap_said_with_two_arms_keeps_its_or_nothing() {
    // the struct is narrowed by both arms' tests, not only the last one's
    let src = "u: { a: Int32, b: match a { > 0 => 1, 0 => 2, _ => never } };";
    shows(&format!("{src} x: (u & {{ a: 0 }}).b;"), "x", "2");
    fails(&format!("{src} x: (u & {{ a: -1 }}).a;"), "x");
    let left = program(src).what_is_left("u").unwrap();
    assert!(left.contains("(or nothing)"), "{left}");
}

#[test]
fn arm_names_a_new_value() {
    let src = "s: { n: Int32, v: match n { m & Int8 => m * 2, _ => 0 } };\n";
    shows(&format!("{src}x: (s & {{ n: 5 }}).v;"), "x", "10");
    shows(&format!("{src}x: (s & {{ n: 500 }}).v;"), "x", "0");
}

const DESCRIBE: &str = "\
describe: { v: _, word: match v {
    0         => \"zero\",
    [p, q]    => \"a pair\",
    []        => \"empty\",
    _ & Str   => \"text\",
    _         => \"something else\",
} };
";

#[test]
fn arm_takes_the_value_apart() {
    let d = |v: &str, word: &str| {
        holds(
            &format!("{DESCRIBE}ok: (describe & {{ v: {v} }}).word == \"{word}\";"),
            "ok",
        )
    };
    d("0", "zero");
    d("[1, 2]", "a pair");
    d("[]", "empty");
    d("\"hi\"", "text");
    d("[1, 2, 3]", "something else");
    d("7", "something else");
    d("{ a: 1 }", "something else");
}

#[test]
fn struct_matched_is_put_in_parentheses() {
    shows("x: match ({ a: 1 }) { { a: n } => n };", "x", "1");
}

// Arms over structs

pub(crate) const SHAPES: &str = "\
Circle:  { r: Float64, area: r * r * 3.0 };
Square:  { side: Float64, area: side * side };
";

#[test]
fn arms_over_structs() {
    holds(
        &format!(
            "{SHAPES}c: Circle & {{ r: 1.float }};\n\
             kind: match c {{\n    a & Circle => \"circle\",\n    b & Square => \"square\",\n}};\n\
             ok: kind == \"circle\";"
        ),
        "ok",
    );
}

#[test]
fn match_refused_when_value_could_fit_two_arms() {
    // The book's own example, `Circle & Square & { r: 1.float, side: 1.float }`, is empty
    // (its two areas differ), so this uses one that is plainly in both.
    let src = "A1: { a: Int32 };\nB1: { b: Int32 };\nv: A1 & B1 & { a: 1, b: 2 };\n\
               k: match v { x & A1 => 1, y & B1 => 2 };";
    fails(src, "k");
}

#[test]
fn book_circle_and_square_example_is_refused() {
    fails(
        &format!(
            "{SHAPES}c2: Circle & Square & {{ r: 1.float, side: 1.float }};\n\
             kind: match c2 {{ a & Circle => \"circle\", b & Square => \"square\" }};"
        ),
        "kind",
    );
}

// Failures are values

pub(crate) const HALF: &str = "\
tag Odd;
half: { n: Int, value: match n % 2 {
    0 => (n / 2).floor,
    _ => Odd,
} };
quarter: { of: Int, value: match (half & { n: of }).value {
    == Odd => Odd,
    h      => (half & { n: h }).value,
} };
";

#[test]
fn half_of_an_even_number() {
    shows(&format!("{HALF}x: (half & {{ n: 4 }}).value;"), "x", "2");
    shows(&format!("{HALF}x: (half & {{ n: -6 }}).value;"), "x", "-3");
}

#[test]
fn half_of_an_odd_number_is_the_tag() {
    holds(
        &format!("{HALF}ok: (half & {{ n: 3 }}).value == Odd;"),
        "ok",
    );
}

#[test]
fn quarter_matches_the_failure() {
    shows(
        &format!("{HALF}x: (quarter & {{ of: 8 }}).value;"),
        "x",
        "2",
    );
    holds(
        &format!("{HALF}ok: (quarter & {{ of: 6 }}).value == Odd;"),
        "ok",
    );
    holds(
        &format!("{HALF}ok: (quarter & {{ of: 5 }}).value == Odd;"),
        "ok",
    );
}

// Proving a field is there

const AREA_OF: &str = "\
HasArea: { area: Float64 };
Circle:  { r: Float64, area: r * r * 3.0 };
tag NoArea;
area_of: { thing: _, area: match thing {
    s & HasArea => s.area,
    _           => NoArea,
} };
";

#[test]
fn arm_that_fits_proves_the_field() {
    holds(
        &format!("{AREA_OF}ok: (area_of & {{ thing: Circle & {{ r: 1.float }} }}).area == 3;"),
        "ok",
    );
}

#[test]
fn value_without_the_interface_gives_the_default() {
    holds(
        &format!("{AREA_OF}ok: (area_of & {{ thing: 5 }}).area == NoArea;"),
        "ok",
    );
    holds(
        &format!("{AREA_OF}ok: (area_of & {{ thing: {{ side: 1 }} }}).area == NoArea;"),
        "ok",
    );
    // An area that is not a Float64 does not meet HasArea.
    holds(
        &format!("{AREA_OF}ok: (area_of & {{ thing: {{ area: 1 }} }}).area == NoArea;"),
        "ok",
    );
}

#[test]
fn field_of_anything_cannot_be_read() {
    // "thing.area would not" build.
    does_not_build("bad: { thing: _, area: thing.area };");
}
