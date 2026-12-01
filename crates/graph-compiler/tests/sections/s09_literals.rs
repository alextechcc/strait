//! Literals (book, "Literals"): a number written out is the prelude's `numeral` given the
//! text written, and a word written straight after the digits is a suffix, which names the
//! literal maker whose `suffix` it is. A suffix is seen where its maker's file is.

use crate::support::*;
use graph_compiler::book::include::Files;
use graph_compiler::book::{BookProgram, Error};

#[test]
fn a_number_is_the_preludes_number_given_its_text() {
    holds(
        "a: 1_609.344;\nb: (numeral: { text: \"1_609.344\" }).value;\nok: a == b and a == 1609344 / 1000;",
        "ok",
    );
    shows("x: (numeral: { text: \"-12.5\" }).value;", "x", "-12.5");
    shows("x: -0.25;", "x", "-0.25");
    shows("x: 007;", "x", "7");
    shows("x: 1 / 3 * 3;", "x", "1");
    shows("x: 1_000_000;", "x", "1000000");
    // the library's own numbers are made by it too: `Int8` is `Int: Within: { lo: -128, hi: 127 }`
    holds("ok: 127 is Int8 and not (128 is Int8) and not (-129 is Int8);", "ok");
}

#[test]
fn a_programs_own_number_does_not_change_what_a_number_is() {
    // the program's `numeral` hides the library's for the program's names, not for literals
    let src = "numeral: { text: Str, value: 0 };\nx: 1.5;\ny: (numeral: { text: \"7\" }).value;";
    shows(src, "x", "1.5");
    shows(src, "y", "0");
}

const PERCENT: &str = "percent: { ..Literal, suffix: \"pct\", value: number / 100 };\n";

#[test]
fn a_suffix_names_the_maker_whose_suffix_it_is() {
    holds(&format!("{PERCENT}ok: 12pct == 3 / 25;"), "ok");
    holds(&format!("{PERCENT}ok: -50pct == -1 / 2;"), "ok");
    holds(&format!("{PERCENT}ok: 2.5pct == (percent: {{ text: \"2.5\" }}).value;"), "ok");
    // the name says nothing: only the field does
    holds("anything: { ..Literal, suffix: \"x\", value: number * 2 };\nok: 4x == 8;", "ok");
    // a maker need not be `Literal`: any definition whose braces write `suffix`
    holds("twice: { suffix: \"tw\", text: Str, value: (numeral: { text }).value * 2 };\nok: 3tw == 6;", "ok");
}

#[test]
fn a_suffix_no_maker_has_is_an_error_at_the_literal() {
    let e = source("a: 1;\nx: 5zz;").evaluate().err().map(|e| (e.code, e.line(), e.message.clone()));
    let (code, line, msg) = e.expect("does not build");
    assert_eq!((code, line), ("E-SUFFIX", 2), "{msg}");
    assert!(msg.contains("`5zz`") && msg.contains("`zz`"), "{msg}");
}

#[test]
fn an_error_in_a_maker_points_at_the_literal() {
    // the maker has a value for some digits only: a digit is 0 to 9
    let digit = "digit: { ..Literal, suffix: \"d\", value: match number { n: <= 9 => n, _ => never } };\n\nx: 5d;\n";
    shows(digit, "x", "5");
    let src = format!("{digit}y: 12d;");
    let src = src.as_str();
    let e = match source(src).evaluate() {
        Err(e) => e,
        Ok(p) => p.show("y").err().expect("`12d` has no value"),
    };
    assert_eq!(e.line(), 4, "{}", e.text());
    assert!(e.text().contains("`12d` is made by `digit`"), "{}", e.text());
}

const FILES: &[(&str, &str)] = &[
    ("a.graph", "in_a: { ..Literal, suffix: \"u\", value: number + 1 };\n"),
    ("b.graph", "in_b: { ..Literal, suffix: \"u\", value: number + 2 };\n"),
    // c sees a's maker
    ("c.graph", "include \"a.graph\";\nc_value: 1u;\n"),
    // d's own maker hides a's, in d
    ("d.graph", "include \"a.graph\";\nmine: { ..Literal, suffix: \"u\", value: number + 3 };\nd_value: 1u;\n"),
    // e has no maker of `w`, and does not see the program's
    ("e.graph", "e_value: 1w;\n"),
];

fn given(src: &str) -> Result<BookProgram, Error> {
    graph_compiler::Source::text(src).files(Files::Given(FILES)).evaluate()
}

fn shown(src: &str, path: &str) -> String {
    let p = given(src).unwrap_or_else(|e| panic!("does not build: {e}\n{src}"));
    p.show(path).unwrap_or_else(|e| panic!("{path}: {e}\n{src}"))
}

#[test]
fn a_suffix_is_seen_where_its_maker_is() {
    // from an included file, and from the files it includes
    assert_eq!(shown("include \"a.graph\";\nx: 1u;", "x"), "2");
    assert_eq!(shown("include \"c.graph\";\nx: 1u;\ny: c_value;", "x"), "2");
    assert_eq!(shown("include \"c.graph\";\ny: c_value;", "y"), "2");
    // d's own maker hides a's in d, and what the program sees of d is d's
    assert_eq!(shown("include \"d.graph\";\ny: d_value;", "y"), "4");
    assert_eq!(shown("include \"d.graph\";\nx: 1u;", "x"), "4");
    // the program's own maker hides every included one, in the program only
    let src = "include \"a.graph\";\ninclude \"d.graph\";\nown: { ..Literal, suffix: \"u\", value: number + 9 };\nx: 1u;\ny: d_value;";
    assert_eq!(shown(src, "x"), "10");
    assert_eq!(shown(src, "y"), "4");
}

#[test]
fn two_included_makers_of_one_suffix_are_an_error_naming_both() {
    let e = given("include \"a.graph\";\ninclude \"b.graph\";\nx: 1u;")
        .err()
        .expect("does not build");
    assert_eq!((e.code, e.line()), ("E-SUFFIX", 3), "{}", e.text());
    assert!(e.message.contains("`in_a`") && e.message.contains("`in_b`"), "{}", e.message);
    // each file alone is fine, and a maker of the program's own settles it
    let src = "include \"a.graph\";\ninclude \"b.graph\";\nmine: { ..Literal, suffix: \"u\", value: number };\nx: 1u;";
    assert_eq!(shown(src, "x"), "1");
    // two makers of one suffix in one file are the same error
    let e = source(&format!("{PERCENT}other: {{ ..Literal, suffix: \"pct\", value: number }};\nx: 1pct;"))
        .evaluate()
        .err()
        .expect("does not build");
    assert_eq!(e.code, "E-SUFFIX", "{}", e.text());
    assert!(e.message.contains("`percent`") && e.message.contains("`other`"), "{}", e.message);
}

#[test]
fn an_included_file_does_not_see_the_programs_makers() {
    let e = given("include \"e.graph\";\nmine: { ..Literal, suffix: \"w\", value: number };\nx: e_value;")
        .err()
        .expect("does not build");
    assert_eq!(e.code, "E-SUFFIX", "{}", e.text());
}

#[test]
fn units_are_written_as_they_are_said() {
    let src = format!(
        "{}trip: 5km + 300m;\ntime: 2h;\nspeed: trip / time;\nlong: 12.5km;\n",
        units()
    );
    holds(&format!("{src}ok: trip.amount == 5.3 and trip.unit.short_name == \"km\";"), "ok");
    holds(&format!("{src}ok: speed.amount == 2.65 and speed.unit.short_name == \"km/h\";"), "ok");
    // the same quantity as the long way
    holds(
        &format!("{src}ok: (same: {{ a: long, b: Kilometres: {{ amount: 12.5 }} }}).value;"),
        "ok",
    );
    holds(&format!("{src}ok: (90s).unit.short_name == \"s\";"), "ok");
}
