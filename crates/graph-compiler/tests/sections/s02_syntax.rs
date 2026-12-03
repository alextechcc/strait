//! Book section 2, "Basic syntax": statements, numbers, text and Bools, patterns, and how operators bind.
//!
//! One test per claim the book makes about what a program gives or that it does not build;
//! a test of something not built yet is ignored with the feature it waits for, and one that
//! depends on an open question names it (`OPEN_QUESTIONS.md`).

use crate::support::*;

// ---------------------------------------------------------------------------------------
// 2. Basic syntax
// ---------------------------------------------------------------------------------------

#[test]
fn statement_gives_its_number() {
    shows("answer: 42;", "answer", "42");
}

#[test]
fn text_is_shown_in_quotes() {
    shows(r#"greeting: "hello";"#, "greeting", r#""hello""#);
}

#[test]
fn statements_come_in_any_order() {
    shows("b: a + 1;\na: 2;", "b", "3");
}

#[test]
fn comments_run_to_end_of_line() {
    shows("a: 2; // a: 3;\n// a: 4;\n", "a", "2");
}

#[test]
fn arrow_writes_the_statement_the_other_way_round() {
    shows("answer: 42;\nafter: answer + 1;", "after", "43");
}

#[test]
fn ratio_is_exactly_one_third() {
    holds("ratio: 1 / 3;\nok: ratio * 3 == 1;", "ok");
}

#[test]
fn one_third_times_three_is_one() {
    shows("x: 1 / 3 * 3;", "x", "1");
}

#[test]
fn minus_sign_before_number_is_part_of_it() {
    shows("x: -128;", "x", "-128");
    shows("x: Int8: -128;", "x", "-128");
}

#[test]
fn decimal_is_the_exact_fraction_it_looks_like() {
    holds("ok: 1609.344 == 1609344 / 1000;", "ok");
}

#[test]
fn exact_decimals_do_not_round() {
    holds("ok: 0.1 + 0.2 == 0.3;", "ok");
}

#[test]
fn exact_arithmetic_does_not_overflow() {
    shows("x: 2000000000 + 2000000000;", "x", "4000000000");
    shows("x: 9223372036854775807 * 4;", "x", "36893488147419103228");
}

#[test]
fn float_sets_are_sets_of_numbers() {
    // "No set of numbers ever rounds": `Float64` is the numbers an f64 holds.
    shows("x: Float64: 1.5;", "x", "1.5");
    fails("x: Float64: 0.1;", "x");
    holds("ok: 0.5 is Float32 and 0.5 is Rational;", "ok");
    holds("ok: not (0.1 is Float64) and 0.1 is Decimal;", "ok");
    // its arithmetic is exact: 2^53 + 1 is a number, though no f64 holds it
    holds("big: (power: { base: 2, n: 53 }).value;\nok: big is Float64 and not (big + 1 is Float64);", "ok");
    // the largest member is f64::MAX, the smallest above 0 the smallest subnormal
    holds("m: ((power: { base: 2, n: 53 }).value - 1) * (power: { base: 2, n: 971 }).value;\nok: m is Float64 and not (m * 2 is Float64);", "ok");
    holds("ok: (power: { base: 2, n: -1074 }).value is Float64 and not ((power: { base: 2, n: -1075 }).value is Float64);", "ok");
}

#[test]
fn f64_of_a_number_is_its_nearest_f64() {
    holds("x: 1.5.f64;\nok: match x { _: F64 => true, _ => false };", "ok");
    shows("x: 1.5.f64;", "x", "1.5f64");
    shows("x: 0.1f64;", "x", "0.1f64");
    shows("x: (1 / 3).f64;", "x", "0.3333333333333333f64");
    shows("x: (1 / 3).f32;", "x", "0.33333334f32");
    // 1.5 is in Float64; one third is not, and a comparison is exact
    holds("ok: 1.5.f64 == 1.5;", "ok");
    holds("ok: (1 / 3).f64 != 1 / 3;", "ok");
}

#[test]
fn an_f64_is_no_number() {
    // an F64 is a struct of the prelude, not a member of any set of numbers
    holds("ok: not (1.5f64 is Number) and 1.5f64 is F64;", "ok");
    shows("x: 0.1f64.holds;", "x", "0.1000000000000000055511151231257827021181583404541015625");
}

#[test]
fn exact_number_meeting_f64_becomes_its_nearest_f64() {
    holds("x: 1.5f64 + 1;\nok: match x { _: F64 => true, _ => false };", "ok");
    holds("x: 1.5f64 + 1;\nok: x == 2.5;", "ok");
    holds("x: 1.5f32 * 2;\nok: match x { _: F32 => true, _ => false };", "ok");
    // two roundings, as Rust's `x * 0.1`: 0.1 becomes 0.1f64 first
    shows("x: 3f64 * 0.1;", "x", "0.30000000000000004f64");
}

#[test]
fn f64_arithmetic_rounds_as_ieee() {
    shows("x: 0.1f64 + 0.2f64;", "x", "0.30000000000000004f64");
    shows("x: 0.1f32 + 0.2f32;", "x", "0.3f32");
    // ties to even: 2^53 + 1 is halfway, and goes to 2^53
    shows("x: 9007199254740992f64 + 1f64;", "x", "9007199254740992f64");
    // `-0f64` is the literal `-0`, which is 0; the zero with the sign is `-(0f64)`
    shows("x: -0f64;", "x", "0f64");
    shows("x: -(0f64);", "x", "-(0f64)");
    shows("x: (0f64 * -1).holds;", "x", "MinusZero");
}

#[test]
fn an_f32_meeting_an_f64_becomes_an_f64() {
    shows("x: 1.5f32 + 1.5f64;", "x", "3f64");
    holds("ok: 0.1f32 == 0.1f32.f64;", "ok");
    // an F32 and an F64 compare exactly
    holds("ok: 0.1f32 != 0.1f64;", "ok");
}

#[test]
fn comparing_exact_with_float_is_exact() {
    // 0.1 is not in Float64, so the nearest F64 is not exactly one tenth.
    shows("x: 0.1f64 == 0.1;", "x", "false");
    shows("x: 0.5f64 == 0.5;", "x", "true");
    shows("x: 0.1f64 > 0.1;", "x", "true");
}

#[test]
fn a_match_on_an_f64_reads_what_it_holds() {
    shows("w: match 0f64.holds { 0 => \"zero\", _ => \"other\" };", "w", "\"zero\"");
    shows("w: match (0f64 / 0f64).holds { NotANumber => \"nan\", _ => \"other\" };", "w", "\"nan\"");
}

#[test]
fn exact_division_by_zero_has_no_value() {
    fails("x: 1 / 0;", "x");
}

#[test]
fn exact_remainder_by_zero_has_no_value() {
    fails("x: 7 % 0;", "x");
}

#[test]
fn remainder_of_whole_numbers() {
    shows("x: 7 % 3;", "x", "1");
}

#[test]
#[ignore = "OPEN_QUESTIONS #11"]
fn remainder_of_negative_number_follows_rust() {
    shows("x: -7 % 2;", "x", "-1");
}

#[test]
fn exact_division_with_divisor_known_not_zero() {
    shows(
        "d: { n: Int: > 0, v: 10 / n };\nx: (d: { n: 4 }).v * 2;",
        "x",
        "5",
    );
}

#[test]
fn float_division_by_zero_does_what_rust_does() {
    holds("x: 1f64 / 0f64;\nok: x > 1000000f64;", "ok");
    shows("x: (1f64 / 0f64).holds;", "x", "Infinity");
    shows("x: (-1f64 / 0f64).holds;", "x", "MinusInfinity");
    shows("x: 1f64 / -(0f64);", "x", "(F64: { holds: MinusInfinity })");
    // 0.0 / 0.0 is not a number, which is not equal to itself.
    holds("n: 0f64 / 0f64;\nok: n != n;", "ok");
}

#[test]
fn bools_combine_with_and_or_not() {
    shows("x: true and not false;", "x", "true");
    shows("x: false or true;", "x", "true");
    shows("x: true and false;", "x", "false");
    shows("x: not true;", "x", "false");
}

#[test]
fn comparisons_give_bools() {
    shows("x: 3 < 4;", "x", "true");
    shows("x: 3 >= 4;", "x", "false");
    shows("x: 3 != 4;", "x", "true");
    shows("x: 2 <= 2;", "x", "true");
    shows("x: 2 == 2;", "x", "true");
    shows("x: 2 > 2;", "x", "false");
}

#[test]
fn sized_whole_number_sets() {
    shows("x: Int8: 127;", "x", "127");
    fails("x: Int8: 128;", "x");
    fails("x: UInt8: -1;", "x");
    shows("x: UInt8: 255;", "x", "255");
    shows(
        "x: Int64: 9223372036854775807;",
        "x",
        "9223372036854775807",
    );
    fails("x: Int64: 9223372036854775808;", "x");
    shows(
        "x: UInt64: 18446744073709551615;",
        "x",
        "18446744073709551615",
    );
}

#[test]
fn rational_int_nat() {
    holds("x: Rational: 1 / 2;\nok: x * 2 == 1;", "ok");
    fails("x: Int: 1 / 2;", "x");
    shows("x: Nat: 0;", "x", "0");
    fails("x: Nat: -1;", "x");
}

#[test]
fn number_str_bool_sets() {
    holds("x: (Number | F64): 1.5f64;\nok: x == 1.5;", "ok");
    shows("x: Number: 7;", "x", "7");
    fails(r#"x: Str: 3;"#, "x");
    shows("x: Bool: true;", "x", "true");
    fails("x: Bool: 1;", "x");
}

// Patterns

#[test]
fn pattern_named_set() {
    shows("x: Int32: 5;", "x", "5");
}

#[test]
fn pattern_name_is_what_it_is_known_to_be() {
    shows("a: 3;\nx: a;", "x", "3");
}

#[test]
fn pattern_underscore_is_anything() {
    shows("x: _;\nx: 5;", "x", "5");
}

#[test]
fn pattern_comparison() {
    shows("x: > 0;\nx: 5;", "x", "5");
    fails("x: > 0;\nx: -1;", "x");
    shows("hi: 10;\nx: <= hi;\nx: 10;", "x", "10");
    shows("a: 4;\nx: Int: == a;", "x", "4");
}

#[test]
fn pattern_worked_out() {
    shows("w: 3;\nh: 4;\nx: w * h;", "x", "12");
    shows("a: 3;\nx: a + 1;", "x", "4");
}

#[test]
fn pattern_either() {
    let small = "Small: 1 | 2 | 3;\n";
    shows(&format!("{small}x: Small: 2;"), "x", "2");
    fails(&format!("{small}x: Small: 4;"), "x");
}

#[test]
fn pattern_both() {
    let adult = "Adult: Int: >= 18;\n";
    shows(&format!("{adult}x: Adult: 30;"), "x", "30");
    shows(&format!("{adult}x: Adult: 18;"), "x", "18");
    fails(&format!("{adult}x: Adult: 17;"), "x");
    fails(&format!("{adult}x: Adult: 37 / 2;"), "x");
}

#[test]
fn teen_is_from_thirteen_to_nineteen() {
    let teen = "Teen: Int: >= 13: < 20;\n";
    shows(&format!("{teen}x: Teen: 13;"), "x", "13");
    shows(&format!("{teen}x: Teen: 19;"), "x", "19");
    fails(&format!("{teen}x: Teen: 20;"), "x");
    fails(&format!("{teen}x: Teen: 12;"), "x");
}

#[test]
fn in_list_is_its_members() {
    let primes = "primes: [2, 3, 5, 7];\nPrime: in primes;\n";
    shows(&format!("{primes}x: Prime: 5;"), "x", "5");
    fails(&format!("{primes}x: Prime: 4;"), "x");
}

#[test]
#[ignore = "OPEN_QUESTIONS #10"]
fn in_list_is_the_same_set_as_either() {
    holds(
        "primes: [2, 3, 5, 7];\nPrime: in primes;\nok: Prime == (2 | 3 | 5 | 7);",
        "ok",
    );
}

#[test]
fn parentheses_only_group() {
    shows("x: (2 + 3) * 4;", "x", "20");
}

#[test]
fn times_binds_tighter_than_plus() {
    shows("x: 2 + 3 * 4;", "x", "14");
    shows("x: 7 - 6 / 2;", "x", "4");
    shows("x: 2 + 7 % 4;", "x", "5");
}

#[test]
fn same_rank_groups_from_the_left() {
    shows("x: 10 - 3 - 2;", "x", "5");
    shows("x: 12 / 3 / 2;", "x", "2");
}

#[test]
fn dot_binds_most_tightly() {
    // `-3` is one number, and `.abs` binds to it before `*`.
    shows("x: 2 * -3.abs;", "x", "6");
    shows("x: -3.abs;", "x", "3");
}

#[test]
fn comparisons_bind_tighter_than_and() {
    shows("x: 1 < 2 and 3 < 4;", "x", "true");
    shows("x: 1 + 1 == 2 or 1 > 2;", "x", "true");
}

#[test]
fn comparison_binds_tighter_than_ampersand() {
    // `(1 + 1 == 2): true` is true; read as `1 + 1 == (2: true)` it would have no value.
    shows("x: 1 + 1 == 2: true;", "x", "true");
}

#[test]
fn and_binds_tighter_than_ampersand() {
    // `(false and true): true` is `false: true`, which is empty. Read as
    // `false and (true: true)` it would be false.
    fails("x: false and true: true;", "x");
}

#[test]
fn ampersand_binds_tighter_than_bar() {
    // `3 | (4: 5)` is `3 | never`, which is 3. Read as `(3 | 4): 5` it would be empty.
    shows("x: 3 | (4: 5);", "x", "3");
}

#[test]
fn reserved_words_cannot_be_names() {
    // (straight before a statement's `:` each is a name: "Names", below)
    for w in [
        "match", "for", "in", "and", "or", "not", "include", "extern", "as", "fn", "any",
        "never", "if", "then", "else", "where", "impl", "static",
    ] {
        rejected(&format!("x: {w};"));
    }
    // `type` is a name like any other
    shows("type: 3;", "type", "3");
    // `id` is a value; on the left of `:` it is the field `id`, read with `.id`
    shows("t: { id: 3 };\nx: t.id;", "x", "3");
    shows("t: { id };\nx: t.id == t.id;", "x", "true");
    // `tag` is a name like any other
    shows("tag: 3;", "tag", "3");
}

#[test]
fn remainder_of_any_exact_numbers() {
    // what is left after taking whole `b`s away, toward zero, as Rust's `%` (section 2)
    shows("x: 3.5 % 1;", "x", "0.5");
    shows("x: -3.5 % 1;", "x", "-0.5");
    shows("x: 7 % 2.5;", "x", "2");
    shows("x: 1 / 3 % (1 / 4);", "x", "1 / 12");
}

// ---------------------------------------------------------------------------------------
// 2. Basic syntax, "Names"
// ---------------------------------------------------------------------------------------

#[test]
fn a_quoted_name_is_the_plain_name_with_the_same_text() {
    let src = r#"row: { "data-row": "4", "title": "Home" };
key: row."data-row";
title: row.title;
alike: (same: { a: row, b: { title: "Home", "data-row": "4" } }).value;
"#;
    shows(src, "key", r#""4""#);
    shows(src, "title", r#""Home""#);
    holds(src, "alike");
    // a value is shown with the name as it must be written
    shows(src, "row", r#"{ "data-row": "4", title: "Home" }"#);
    // a file's statement, and a walk over the names
    shows("\"top-level\": 3;\nn: 1;", "n", "1");
    shows(r#"names: [k for [k, _] in { "a-b": 1, c: 2 }];"#, "names", r#"["a-b", "c", "self"]"#);
    // `-` outside quotes is subtraction
    shows("data: 5;\nrow: 2;\nd: data-row;", "d", "3");
}

#[test]
fn a_word_of_the_language_before_a_colon_is_a_name() {
    let src = r#"label: { for: "email", type: "text", in: 2, match: 3 };
f: label.for;
t: label.type;
n: label.in + label.match;
"#;
    shows(src, "f", r#""email""#);
    shows(src, "t", r#""text""#);
    shows(src, "n", "5");
    shows("for: 4;\n\"data-row\": 2;\nk: 1;", "k", "1");
}
