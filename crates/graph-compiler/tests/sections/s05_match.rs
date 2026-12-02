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
        &format!("{SIGN}ok: (sign: {{ n: 0 }}).word == \"zero\";"),
        "ok",
    );
    holds(
        &format!("{SIGN}ok: (sign: {{ n: 5 }}).word == \"positive\";"),
        "ok",
    );
    holds(
        &format!("{SIGN}ok: (sign: {{ n: -5 }}).word == \"negative\";"),
        "ok",
    );
}

#[test]
fn match_of_a_known_value() {
    shows("x: match 7 { > 5 => 1, _ => 0 };", "x", "1");
}

#[test]
fn arms_are_tried_top_to_bottom() {
    shows("x: match 7 { _ => 0, > 5 => 1 };", "x", "0");
    shows("x: match 3 { > 5 => 1, < 5 => 2, _ => 0 };", "x", "2");
    shows("x: match 3 { < 5 => 2, _ => 0, > 5 => 1 };", "x", "2");
}

#[test]
fn a_value_fitting_two_arms_takes_the_first() {
    shows("x: match 5 { > 0 => 1, > 3 => 2, _ => 0 };", "x", "1");
    shows("x: match 5 { > 3 => 2, > 0 => 1, _ => 0 };", "x", "2");
}

#[test]
fn overlapping_arms_on_an_int32_given_while_running_pick_the_first() {
    let src = "s: { n: Int32, w: match n { > 3 => 2, > 0 => 1, _ => 0 } };
";
    shows(&format!("{src}x: (s: {{ n: 5 }}).w;"), "x", "2");
    shows(&format!("{src}x: (s: {{ n: 2 }}).w;"), "x", "1");
    shows(&format!("{src}x: (s: {{ n: -2 }}).w;"), "x", "0");
}

#[test]
fn inside_a_later_arm_the_value_is_in_none_of_the_arms_above() {
    // in the second arm `m` is known not to be a Str: `m + 1` builds
    let src = "t: { n: Int32 | Str, v: match n { Str => 0, m: _ => m + 1 } };\n";
    shows(&format!("{src}x: (t: {{ n: 4 }}).v;"), "x", "5");
    // in the arm `> 0`, after `> 10`, the value is at most 10: it fits an Int8
    let src = "t: { n: Int32, v: match n { > 10 => 0, m: > 0 => (m: Int8) + 1, _ => 0 } };\n";
    shows(&format!("{src}x: (t: {{ n: 7 }}).v;"), "x", "8");
}

#[test]
fn a_later_arm_sees_the_name_matched_without_what_the_arms_above_took() {
    // in the `_` arm, `n` is `UInt8` without 0: `n - 1` is at least 0, and `200 / n` divides
    // by a number that is not 0
    let src = "d: { n: UInt8, r: match n { 0 => 0, _ => n - 1 } };\n";
    assert_eq!(type_of(&format!("{src}v: d.r;"), "v"), "Int: >= 0: <= 254");
    shows(&format!("{src}v: (d: {{ n: 7 }}).r;"), "v", "6");
    let src = "d: { n: UInt8, r: match n { 0 => 0, _ => 200 / n } };\n";
    assert_eq!(type_of(&format!("{src}v: d.r;"), "v"), "Rational: >= 0: <= 200");
    // `Str` taken above: the `_` arm's `n` is an `Int32`, and `n + 1` builds
    let src = "t: { n: Int32 | Str, v: match n { Str => 0, _ => n + 1 } };\n";
    shows(&format!("{src}x: (t: {{ n: 4 }}).v;"), "x", "5");
    shows(&format!("{src}x: (t: {{ n: \"a\" }}).v;"), "x", "0");
}

#[test]
fn inside_an_arm_the_name_matched_is_in_the_arms_set() {
    // `n` is above 0 in the first arm and at most 0 in the second
    let src = "o: { n: Int8, g: match n { > 0 => n, _ => 0 - n } };\n";
    assert_eq!(type_of(&format!("{src}v: o.g;"), "v"), "Int: >= 0: <= 128");
    // each arm between two others: at most 10 after `> 10`, at least -10 after `< -10`
    let src = "o: { n: Int8, g: match n { > 10 => 0, < -10 => 0, _ => n } };\n";
    assert_eq!(type_of(&format!("{src}v: o.g;"), "v"), "Int: >= -10: <= 10");
}

#[test]
fn a_name_narrowed_in_an_arm_is_the_same_name() {
    // `^n` in the arm still names the `n` the matched one hides, not the one matched
    let src = "o: { n: Int8, f: { n: UInt8, g: match n { 0 => ^n, _ => n - 1 } } };\n";
    assert_eq!(type_of(&format!("{src}v: o.f.g;"), "v"), "Int: >= -128: <= 254");
    // a name an arm's pattern makes is still new, and hides the one matched
    let src = "o: { n: UInt8, g: match n { 0 => 0, n: _ => n } };\n";
    assert_eq!(type_of(&format!("{src}v: o.g;"), "v"), "UInt8");
}

#[test]
fn a_field_read_matched_is_narrowed_in_later_arms() {
    let src = "p: { at: { x: UInt8 }, r: match at.x { 0 => 0, _ => at.x - 1 } };\n";
    assert_eq!(type_of(&format!("{src}v: p.r;"), "v"), "Int: >= 0: <= 254");
    shows(&format!("{src}v: (p: {{ at: {{ x: 9 }} }}).r;"), "v", "8");
}

fn warnings_of(src: &str) -> Vec<String> {
    source(src).evaluate().unwrap_or_else(|e| panic!("{e}")).warnings().iter().map(|w| format!("{}: {}", w.code, w.text())).collect()
}

#[test]
fn an_arm_the_arms_above_always_take_first_is_warned_about() {
    // `> 3` after `> 0`: every value it would take is taken above
    let w = warnings_of("s: { n: Int32, w: match n { > 0 => 1, > 3 => 2, _ => 0 } };");
    assert!(w.iter().any(|w| w.contains("W-ARM-NEVER") && w.contains("`> 0` (line 1) above it fits every value it would")), "{w:?}");
    // an arm after `_`
    let w = warnings_of("s: { n: Int32, w: match n { _ => 0, 3 => 1 } };");
    assert!(w.iter().any(|w| w.contains("W-ARM-NEVER")), "{w:?}");
    // `_` after arms that cover every value
    let w = warnings_of("s: { b: Bool, w: match b { true => 1, false => 0, _ => 2 } };");
    assert!(w.iter().any(|w| w.contains("W-ARM-NEVER")), "{w:?}");
    // arms that overlap only in part are each taken: no warning
    let w = warnings_of("s: { n: Int32, w: match n { > 3 => 2, > 0 => 1, _ => 0 } };");
    assert!(!w.iter().any(|w| w.contains("W-ARM-NEVER")), "{w:?}");
}

#[test]
fn arms_over_kinds_of_events_are_each_taken() {
    // the kinds differ only in their ids: taking the first kind's pattern off the value
    // leaves the others (OPEN_QUESTIONS 100, I1)
    let src = "\
Load:   { id, value: Str };
Done:   { id, request: Load, contents: Str };
Failed: { id, request: Load, error: Str };
viewer: {
    id,
    steps: [Event; _],
    shown: match steps[0] {
        l: Load   => l.value,
        r: Done   => r.contents,
        f: Failed => f.error,
        _         => \"\",
    },
};";
    let w = warnings_of(src);
    assert!(!w.iter().any(|w| w.contains("W-ARM-NEVER")), "{w:?}");
    // `None` taken off first: what is left is still compared as a value not known
    let none_first = src.replace("        l: Load   => l.value,", "        None      => \"\",\n        l: Load   => l.value,");
    let w = warnings_of(&none_first);
    assert!(!w.iter().any(|w| w.contains("W-ARM-NEVER")), "{w:?}");
}

#[test]
fn default_arm_taken_when_no_other_fits() {
    shows("x: match 2 { 3 => 1, _ => 0 };", "x", "0");
}

#[test]
fn in_the_default_arm_the_value_is_in_no_other_arm() {
    // In the arm `m`, `m` is known not to be a Str, so it is an Int32 and `m + 1` builds.
    let src = "t: { n: Int32 | Str, v: match n { _: Str => 0, m => m + 1 } };\n";
    shows(&format!("{src}x: (t: {{ n: 4 }}).v;"), "x", "5");
    shows(&format!("{src}x: (t: {{ n: \"a\" }}).v;"), "x", "0");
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
    does_not_build("f: { o: Int32 | None, value: match o { v: Int32 => v } };");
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
    shows(&format!("{src} x: (s: {{ n: 3 }}).w;"), "x", "1");
    shows(&format!("{src} x: (s: {{ n: -3 }}).w;"), "x", "2");
    fails(&format!("{src} x: (s: {{ n: 0 }}).w;"), "x");
    // a narrower input
    shows(
        "s: { n: Int32: > 0, w: match n { > 0 => 1 } }; x: (s: { n: 3 }).w;",
        "x",
        "1",
    );
}

#[test]
fn the_structs_conditions_count_as_known() {
    let src = "c: { n: Int32, n > 0: true, value: Int32: match n { m: > 0 => m } };";
    builds(src);
    shows(&format!("{src} x: (c: {{ n: 4 }}).value;"), "x", "4");
    fails(&format!("{src} x: (c: {{ n: -4 }}).value;"), "x");
    builds("s: { n: Int32, n != 0: true, w: match n { > 0 => 1, < 0 => 2 } };");
}

#[test]
fn a_gap_said_with_two_arms_keeps_its_or_nothing() {
    // the struct is narrowed by both arms' tests, not only the last one's
    let src = "u: { a: Int32, b: match a { > 0 => 1, 0 => 2, _ => never } };";
    shows(&format!("{src} x: (u: {{ a: 0 }}).b;"), "x", "2");
    fails(&format!("{src} x: (u: {{ a: -1 }}).a;"), "x");
    let left = program(src).what_is_left("u").unwrap();
    assert!(left.contains("(or nothing)"), "{left}");
}

#[test]
fn arm_names_a_new_value() {
    let src = "s: { n: Int32, v: match n { m: Int8 => m * 2, _ => 0 } };\n";
    shows(&format!("{src}x: (s: {{ n: 5 }}).v;"), "x", "10");
    shows(&format!("{src}x: (s: {{ n: 500 }}).v;"), "x", "0");
}

const DESCRIBE: &str = "\
describe: { v: _, word: match v {
    0         => \"zero\",
    [p, q]    => \"a pair\",
    []        => \"empty\",
    _: Str   => \"text\",
    _         => \"something else\",
} };
";

#[test]
fn arm_takes_the_value_apart() {
    let d = |v: &str, word: &str| {
        holds(
            &format!("{DESCRIBE}ok: (describe: {{ v: {v} }}).word == \"{word}\";"),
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
Circle:  { r: F64, area: r * r * 3.0 };
Square:  { side: F64, area: side * side };
";

#[test]
fn arms_over_structs() {
    holds(
        &format!(
            "{SHAPES}c: Circle: {{ r: 1f64 }};\n\
             kind: match c {{\n    a: Circle => \"circle\",\n    b: Square => \"square\",\n}};\n\
             ok: kind == \"circle\";"
        ),
        "ok",
    );
}

#[test]
fn a_value_in_two_struct_arms_takes_the_first() {
    let src = "A1: { a: Int32 };\nB1: { b: Int32 };\nv: A1: B1: { a: 1, b: 2 };\n\
               k: match v { x: A1 => 1, y: B1 => 2 };";
    shows(src, "k", "1");
}

#[test]
fn book_circle_and_square_example_is_refused() {
    fails(
        &format!(
            "{SHAPES}c2: Circle: Square: {{ r: 1f64, side: 1f64 }};\n\
             kind: match c2 {{ a: Circle => \"circle\", b: Square => \"square\" }};"
        ),
        "kind",
    );
}

// Failures are values

pub(crate) const HALF: &str = "\
Odd: id;
half: { n: Int, value: match n % 2 {
    0 => (n / 2).floor,
    _ => Odd,
} };
quarter: { of: Int, value: match (half: { n: of }).value {
    == Odd => Odd,
    h      => (half: { n: h }).value,
} };
";

#[test]
fn half_of_an_even_number() {
    shows(&format!("{HALF}x: (half: {{ n: 4 }}).value;"), "x", "2");
    shows(&format!("{HALF}x: (half: {{ n: -6 }}).value;"), "x", "-3");
}

#[test]
fn half_of_an_odd_number_is_the_tag() {
    holds(
        &format!("{HALF}ok: (half: {{ n: 3 }}).value == Odd;"),
        "ok",
    );
}

#[test]
fn quarter_matches_the_failure() {
    shows(
        &format!("{HALF}x: (quarter: {{ of: 8 }}).value;"),
        "x",
        "2",
    );
    holds(
        &format!("{HALF}ok: (quarter: {{ of: 6 }}).value == Odd;"),
        "ok",
    );
    holds(
        &format!("{HALF}ok: (quarter: {{ of: 5 }}).value == Odd;"),
        "ok",
    );
}

// Proving a field is there

const AREA_OF: &str = "\
HasArea: { area: F64 };
Circle:  { r: F64, area: r * r * 3.0 };
NoArea: id;
area_of: { thing: _, area: match thing {
    s: HasArea => s.area,
    _           => NoArea,
} };
";

#[test]
fn arm_that_fits_proves_the_field() {
    holds(
        &format!("{AREA_OF}ok: (area_of: {{ thing: Circle: {{ r: 1f64 }} }}).area == 3;"),
        "ok",
    );
}

#[test]
fn value_without_the_interface_gives_the_default() {
    holds(
        &format!("{AREA_OF}ok: (area_of: {{ thing: 5 }}).area == NoArea;"),
        "ok",
    );
    holds(
        &format!("{AREA_OF}ok: (area_of: {{ thing: {{ side: 1 }} }}).area == NoArea;"),
        "ok",
    );
    // An area that is not a F64 does not meet HasArea.
    holds(
        &format!("{AREA_OF}ok: (area_of: {{ thing: {{ area: 1 }} }}).area == NoArea;"),
        "ok",
    );
}

#[test]
fn field_of_anything_cannot_be_read() {
    // "thing.area would not" build.
    does_not_build("bad: { thing: _, area: thing.area };");
}

// ---------------------------------------------------------------------------------------
// A field nothing narrows is its set (OPEN_QUESTIONS #95, decided 2026-11-28), and a set
// flows through the arms of a `match` in order (#123): each arm takes the part of what is
// still left that its pattern holds, and the value is the union of what the arms give. What
// Rust is left with, where each field nobody narrows is an input it gives, is the test made
// as the program runs, with the same set.
// ---------------------------------------------------------------------------------------

const OPTIONAL_BODY: &str = "\
T:          { body: Str | None, out: match body { b: Str => b, _ => \"\" } };
given:      T: { body: \"milk\" };
none_given: T: {};
";

/// Run from Rust, the field is an input: one value Rust gives, so what is left is the test
/// made as the program runs, and its set is what each arm may give.
#[test]
fn a_field_nothing_narrows_is_an_input_to_rust() {
    shows(OPTIONAL_BODY, "given.out", "\"milk\"");
    let left = program(OPTIONAL_BODY).what_is_left("T").unwrap();
    assert!(left.contains("match (body is Str)"), "{left}");
}

/// The designer's reading (OPEN_QUESTIONS #95, option B, and #123): the field holds its set,
/// which flows through the arms: each takes its part, and the value is the union.
#[test]
fn a_field_nothing_narrows_holds_its_set() {
    shows(OPTIONAL_BODY, "given.out", "\"milk\"");
    // `Str` to the first arm (`b` is all of `Str`), `None` to `_`
    assert_eq!(type_of(OPTIONAL_BODY, "none_given.out"), "Str | \"\"");
    // a union of several sets: each arm takes its part
    assert_eq!(
        type_of(
            "U: { v: Int32 | Str | None, w: match v { Int32 => \"n\", Str => \"s\", _ => \"other\" } };\n\
             u: U: {};",
            "u.w"
        ),
        "\"n\" | \"s\" | \"other\""
    );
    // an arm that holds the whole set takes all of it, and the arms below get nothing
    shows(
        "A: { v: Str | None, w: match v { Str | None => \"all\", Str => \"s\", _ => \"\" } };\n\
         a: A: {};",
        "a.w",
        "\"all\"",
    );
    // after a narrower arm, it takes what is left
    assert_eq!(
        type_of(
            "A: { v: Str | None, w: match v { Str => \"s\", Str | None => \"all\", _ => \"\" } };\n\
             a: A: {};",
            "a.w"
        ),
        "\"s\" | \"all\""
    );
    // a struct pattern takes the structs of the set it holds
    let p = "P: { p: { x: Int32 } | None, w: match p { { x: Int32 } => \"point\", _ => \"none\" } };\n\
             q: P: {};\n\
             r: P: { p: { x: 3 } };";
    assert_eq!(type_of(p, "q.w"), "\"point\" | \"none\"");
    shows(p, "r.w", "\"point\"");
    // narrowing, then matching
    shows(
        "N: { v: Str | None, w: match v { b: Str => b, _ => \"\" } };\n\
         n: N: { v: Str };\n\
         m: n: { v: \"tea\" };",
        "m.w",
        "\"tea\"",
    );
    assert_eq!(
        type_of(
            "N: { v: Str | None, w: match v { b: Str => b, _ => \"\" } };\n\
             n: N: { v: Str };",
            "n.w"
        ),
        "Str"
    );
}
