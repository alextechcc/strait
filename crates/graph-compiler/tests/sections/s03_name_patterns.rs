//! Copying conditions (OPEN_QUESTIONS 5) and testing against a name in a pattern
//! (OPEN_QUESTIONS 40), as decided from the analysis of names and scopes.

use crate::support::*;

#[test]
fn copy_takes_conditions_along() {
    // `..` copies every statement, conditions included (section 3, "Copying")
    let span = "Span: { lo: Int32, hi: Int32, lo <= hi: true };\n";
    shows(
        &format!("{span}u: {{ ..Span, lo: 2, hi: 9 }};\nr: u.hi;"),
        "r",
        "9",
    );
    fails(
        &format!("{span}t: {{ ..Span, lo: 9, hi: 2 }};\nr: t.hi;"),
        "r",
    );
}

#[test]
fn a_copied_condition_keeps_the_names_of_where_it_was_written() {
    // `k` is a name the arm made, not a field: in the copy it still means 5
    let mk = "mk: { a: Int32, v: match a { k => { x: k, y: k, k > 0: true } } };\np: (mk & { a: 5 }).v;\n";
    shows(&format!("{mk}c: {{ ..p, y: 3 }};\nr: c.x;"), "r", "5");
    shows(&format!("{mk}c: {{ ..p, x: -1 }};\nr: c.y;"), "r", "5");
}

#[test]
fn units_product_can_be_added_after_copying() {
    // section 11: the offset check is in the arms of `mul` and `div`, so a product carries no
    // condition, and `+` (which copies its left side) works on it
    let units = crate::support::units();
    let src = format!(
        "{units}\ntrip: Kilometres & {{ amount: 12.5 }};\ntime: Hours & {{ amount: 1 / 4 }};\n\
         sp: trip / time;\nr1: (sp + sp).amount;\nr2: (sp + sp).unit.short_name;\n"
    );
    shows(&src, "r1", "100");
    shows(&src, "r2", "\"km/h\"");
    // and 20 °C times a length still has no meaning
    fails(
        &format!("{units}\ntrip: Kilometres & {{ amount: 12.5 }};\nbad: (DegreesC & {{ amount: 20 }}) * trip;\n"),
        "bad",
    );
}

#[test]
fn caret_in_a_pattern_tests_the_set_it_names() {
    let f = "F: { a: Int8, b: Int32, w: a is ^b };\n";
    shows(&format!("{f}r: (F & {{ a: 1, b: 2 }}).w;"), "r", "false");
    shows(&format!("{f}r: (F & {{ a: 2, b: 2 }}).w;"), "r", "true");
    let g = "G: { a: Int8, b: Int32, w: match a { ^b => 1, _ => 0 } };\n";
    shows(&format!("{g}r: (G & {{ a: 3, b: 3 }}).w;"), "r", "1");
    shows(&format!("{g}r: (G & {{ a: 3, b: 4 }}).w;"), "r", "0");
}

#[test]
fn an_unused_pattern_name_that_hides_another_is_refused() {
    // `b` here would be a new name that fits anything: refused, pointing to `^b`
    does_not_build("F: { a: Int8, b: Int32, w: a is b };");
    does_not_build("G: { a: Int8, b: Int32, w: match a { b => 1 } };");
    // a new name that hides nothing, or that is used, is fine
    shows(
        "H: { k: Int32, w: match k { x => 1 } };\nr: (H & { k: 1 }).w;",
        "r",
        "1",
    );
    shows(
        "H: { k: Int32, w: match k { k => k + 1 } };\nr: (H & { k: 1 }).w;",
        "r",
        "2",
    );
}

#[test]
fn a_pattern_name_that_tests_a_constant_gives_a_warning() {
    let p = graph_compiler::Source::text("limit: 10;\nx: match 3 { limit => 1, _ => 0 };")
        .evaluate()
        .unwrap();
    assert!(p.warnings().iter().any(|w| w.code == "W-PATTERN-CONSTANT"));
    // a tag is what such a name is meant to test: no warning
    let p = graph_compiler::Source::text("tag Odd;\nx: match 3 { Odd => 1, _ => 0 };")
        .evaluate()
        .unwrap();
    assert!(!p.warnings().iter().any(|w| w.code == "W-PATTERN-CONSTANT"));
}
