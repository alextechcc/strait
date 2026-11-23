//! Sets of exact numbers (book: "Numbers, text and Bools", "Patterns", "Narrowing"): each set
//! has one form, so sets written differently that hold the same numbers are the same set,
//! and the compiler sees what is in both, and whether one is inside another, exactly.

use crate::support::*;

#[test]
fn one_set_written_three_ways_is_one_set() {
    let src = "a: Int & >= 0 & <= 255;\nb: UInt8;\nc: Int & in 0..=255;\nsame: a == b;";
    assert_eq!(type_of(src, "a"), "UInt8");
    assert_eq!(type_of(src, "c"), "UInt8");
}

#[test]
fn strict_bounds_on_whole_numbers_are_the_numbers_at_the_ends() {
    let src = "a: Int & > 2 & < 10;\nb: Int & >= 3 & <= 9;";
    assert_eq!(type_of(src, "a"), "Int & >= 3 & <= 9");
    assert_eq!(type_of(src, "b"), "Int & >= 3 & <= 9");
}

#[test]
fn open_bounds_on_every_number_are_kept() {
    assert_eq!(type_of("a: Rational & > 0;", "a"), "Rational & > 0");
    assert_eq!(type_of("a: Rational & > 0 & < 1;", "a"), "Rational & > 0 & < 1");
    assert_eq!(type_of("a: Rational & > 0 & <= 1;\nb: a & < 1;", "b"), "Rational & > 0 & < 1");
}

#[test]
fn a_union_of_ranges_is_one_set() {
    assert_eq!(type_of("a: Int8 | Int16;", "a"), "Int16");
    assert_eq!(type_of("a: (Int & >= 0 & <= 3) | (Int & >= 4 & <= 9);", "a"), "Int & >= 0 & <= 9");
    assert_eq!(
        type_of("a: (Int & < 0) | (Int & > 5);", "a"),
        "Int & (<= -1 | >= 6)"
    );
    assert_eq!(type_of("a: Int & != 3;", "a"), "Int & (<= 2 | >= 4)");
}

#[test]
fn sets_with_nothing_in_common_are_seen_to_be_apart() {
    does_not_build("a: (Int & < 0) & (Int & > 5);");
    does_not_build("a: Rational & > 1 & < 1;");
    does_not_build("a: Int & > 1 & < 2;");
    builds("a: Rational & > 1 & < 2;");
}

#[test]
fn a_match_over_intervals_is_covered_and_apart() {
    // every whole number is below 0, from 0 to 9, or above 9: the arms cover it, and no
    // number fits two of them
    let src = "\
f: { n: Int32, w: match n { < 0 => \"neg\", >= 0 & <= 9 => \"digit\", > 9 => \"big\" } };
a: (f & { n: 5 }).w;
b: (f & { n: -5 }).w;
";
    shows(src, "a", "\"digit\"");
    shows(src, "b", "\"neg\"");
}

#[test]
fn a_value_is_checked_against_open_bounds() {
    shows("x: (Rational & > 0 & < 1) & 1 / 2;", "x", "0.5");
    does_not_build("x: (Rational & > 0 & < 1) & 1;");
    does_not_build("x: (Int & != 3) & 3;");
    shows("x: (Int & != 3) & 4;", "x", "4");
}
