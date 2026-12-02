//! Regexes (book section 2) and `is` (section 5): a regex is a set of texts, and `x is P` asks whether `x` is in `P`.
//!
//! One test per claim the book makes about what a program gives or that it does not build;
//! a test of something not built yet is ignored with the feature it waits for, and one that
//! depends on an open question names it (`OPEN_QUESTIONS.md`).

use crate::support::*;

// ---------------------------------------------------------------------------------------
// Regexes (section 2) and `is` (section 5)
// ---------------------------------------------------------------------------------------

const WORD: &str = "Word: Str: r\"[a-z]+\";\n";

#[test]
fn regex_is_the_set_of_texts_it_matches() {
    shows(&format!("{WORD}w: Word: \"abc\";"), "w", "\"abc\"");
    fails(&format!("{WORD}w: Word: \"Abc\";"), "w");
    // the whole text, not a part of it
    fails(&format!("{WORD}w: Word: \"abc1\";"), "w");
}

#[test]
fn regex_as_match_arms_on_a_known_text() {
    shows(
        "k: match \"hello\" { r\"h.*\" => 1, r\"[0-9]+\" => 2, _ => 3 };",
        "k",
        "1",
    );
}

#[test]
fn regex_asks_only_about_something_known_to_be_a_text() {
    does_not_build("S: { t: Int32 | Str, ok: t is r\"a\" };");
    builds("S: { t: Int32 | Str, ok: match t { s: Str => s is r\"a\", _ => false } };");
}

#[test]
fn regex_arms_that_overlap_take_the_first() {
    // "ab" matches both: the first is taken
    let src = "S: { t: Str, k: match t { r\"a.*\" => 1, r\".*b\" => 2, _ => 3 } };\n";
    shows(&format!("{src}x: (S: {{ t: \"ab\" }}).k;"), "x", "1");
    shows(&format!("{src}x: (S: {{ t: \"cb\" }}).k;"), "x", "2");
    builds("S: { t: Str, k: match t { r\"a.*\" => 1, r\"b.*\" => 2, _ => 3 } };");
}

#[test]
fn regex_arms_must_cover_every_text() {
    builds("S: { t: Str, k: match t { r\"(?s).*\" => 1 } };");
    // `.` does not match a new line: the message names a text no arm matches
    let e = source("S: { t: Str, k: match t { r\".*\" => 1 } };")
        .evaluate()
        .err()
        .expect("does not build");
    assert_eq!(e.code, "E-MATCH");
    assert!(e.message.contains("no arm fits the text \"\\n\""), "{}", e.message);
    // "" is in neither
    let e = source("S: { t: Str, k: match t { r\"(?s)a.*\" => 1, r\"(?s)[^a].*\" => 2 } };")
        .evaluate()
        .err()
        .expect("does not build");
    assert!(e.message.contains("no arm fits the text \"\""), "{}", e.message);
    builds("S: { t: Str, k: match t { r\"(?s)a.*\" => 1, r\"(?s)[^a].*\" => 2, \"\" => 3 } };");
    // a gap said so
    let src = "S: { t: Str, k: match t { r\".*\" => 1, _ => never } };";
    fails(&format!("{src} x: (S: {{ t: \"\\n\" }}).k;"), "x");
    shows(&format!("{src} x: (S: {{ t: \"ab\" }}).k;"), "x", "1");
}

#[test]
fn a_text_value_narrowed_by_a_regex_arm() {
    builds("S: { t: Str, w: Word: match t { x: Word => x, _ => \"none\" } };\nWord: Str: r\"[a-z]+\";");
}

#[test]
fn is_asks_whether_a_value_fits_a_pattern() {
    let src = "Adult: Int: >= 18;\nage: 30;\nname: \"ann\";\nn: 3;\ncolours: [\"red\", \"green\"];\nc: \"blue\";\n";
    holds(&format!("{src}ok: age is Adult;"), "ok");
    holds(&format!("{src}ok: name is r\"[a-z]+\";"), "ok");
    holds(&format!("{src}ok: n is < 4;"), "ok");
    shows(&format!("{src}ok: c is in colours;"), "ok", "false");
    holds(&format!("{src}ok: [1, 2] is [_, _];"), "ok");
    shows(&format!("{src}ok: [1, 2] is [_];"), "ok", "false");
}

#[test]
fn is_binds_as_the_comparisons_do() {
    holds("n: 3;\nok: n is < 4 and n is > 1;", "ok");
    holds("n: 3;\nok: not n is 4;", "ok");
}

#[test]
fn is_is_reserved() {
    // (straight before a statement's `:` it is a name: book, "Basic syntax", "Names")
    rejected("x: is;");
    rejected("n: 3;\nx: is + n;");
}

#[test]
fn is_on_a_set_gives_what_each_part_gives() {
    // a field nobody narrows is its set (OPEN_QUESTIONS #95), and `is` is a `match`: the part
    // below 4 gives `true`, the rest `false` (#123); all of an `Int8` is in `Int32`
    assert_eq!(type_of("S: { n: Int32, small: n is < 4 };", "S.small"), "true | false");
    assert_eq!(type_of("S: { n: Int8, small: n is Int32 };", "S.small"), "true");
    // for Rust, `n` is an input, and the test is made as the program runs
    let left = program("S: { n: Int32, small: n is < 4 };").what_is_left("S").unwrap();
    assert!(left.contains("n < 4") || left.contains("n is < 4"), "{left}");
}

/// OPEN_QUESTIONS 127 (a): `x is P` over a set is the set of its answers, and as a pattern
/// that is the set of what it holds, so `true is (f"{p}{Str}" is Word)` asks whether some text
/// that begins with `p` is a word. The same when a name holds the struct that asks it, whose
/// fields nobody narrows are then each one member to choose: what that changes is a name read
/// as a pattern, not an expression.
#[test]
fn a_test_over_a_set_is_the_set_of_its_answers() {
    let src = "Word: r\"[A-Za-z_][A-Za-z0-9_]*\";\np: \"ab\";\nm: \"a-\";\n\
               some: f\"{p}{Str}\" is Word;\nnone: f\"{m}{Str}\" is Word;\n\
               c: true is (f\"{p}{Str}\" is Word);\nd: true is (f\"{m}{Str}\" is Word);\n\
               g: false is (f\"{p}{Str}\" is Word);\n\
               Begins: { q: Str, value: true is (f\"{q}{Str}\" is Word) };\n\
               b1: Begins: { q: \"a-\" };\nb2: Begins: { q: \"x\" };\n";
    shows(src, "none", "false");
    shows(src, "c", "true");
    shows(src, "d", "false");
    shows(src, "g", "true");
    shows(src, "b1.value", "false");
    shows(src, "b2.value", "true");
}

// A value that is a `Bool` where it has one (`_ => never` elsewhere) is in `Bool`: where it
// has none there is nothing to ask (TODO.md, the widenings the rename pass found).
#[test]
fn a_bool_or_never_is_in_bool() {
    let a = "a: { left: _, right: _, value: match [left, right] { [x: Number, y: Number] => x == y, _ => never } };\n";
    shows(&format!("{a}r: a is {{ left: _, right: _, value: Bool }};"), "r", "true");
    let b = "b: { left: _, value: match left { x: Number => x == 1, _ => never } };\n";
    shows(&format!("{b}r: b is {{ left: _, value: Bool }};"), "r", "true");
    shows("r: number_operators is { eq: { left: _, right: _, value: Bool } };", "r", "true");
}

// A value given while running tested against a struct or list set: each field and member is
// in the set the value's set says it is in, so what that already decides is not tested as the
// program runs (only the length is, here).
#[test]
fn a_run_time_fit_reads_each_part_in_its_set() {
    let left = program("S: { p: [UInt8; _], r: p is [Int32, Int32] };").what_is_left("S.r").unwrap();
    assert_eq!(left.trim(), "S_r: _.p.len == 2;", "{left}");
}
