//! Copying conditions (OPEN_QUESTIONS 5) and testing against a name in a pattern
//! (OPEN_QUESTIONS 40), as decided from the analysis of names and scopes.

use crate::support::*;
use std::path::PathBuf;

/// A directory of its own for this test's files.
fn dir(test: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("graph-patterns-{}-{test}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn write(d: &PathBuf, name: &str, text: &str) -> String {
    let p = d.join(name);
    std::fs::write(&p, text).unwrap();
    format!("{:?}", p.display().to_string())
}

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
    let mk = "mk: { a: Int32, v: match a { k => { x: k, y: k, k > 0: true } } };\np: (mk: { a: 5 }).v;\n";
    shows(&format!("{mk}c: {{ ..p, y: 3 }};\nr: c.x;"), "r", "5");
    shows(&format!("{mk}c: {{ ..p, x: -1 }};\nr: c.y;"), "r", "5");
}

#[test]
fn units_product_can_be_added_after_copying() {
    // section 11: the offset check is in the arms of `mul` and `div`, so a product carries no
    // condition, and `+` (which copies its left side) works on it
    let units = crate::support::units();
    let src = format!(
        "{units}\ntrip: Kilometres: {{ amount: 12.5 }};\ntime: Hours: {{ amount: 1 / 4 }};\n\
         sp: trip / time;\nr1: (sp + sp).amount;\nr2: (sp + sp).unit.short_name;\n"
    );
    shows(&src, "r1", "100");
    shows(&src, "r2", "\"km/h\"");
    // and 20 °C times a length still has no meaning
    fails(
        &format!("{units}\ntrip: Kilometres: {{ amount: 12.5 }};\nbad: (DegreesC: {{ amount: 20 }}) * trip;\n"),
        "bad",
    );
}

#[test]
fn caret_in_a_pattern_tests_the_set_it_names() {
    let f = "F: { a: Int8, b: Int32, w: a is ^b };\n";
    shows(&format!("{f}r: (F: {{ a: 1, b: 2 }}).w;"), "r", "false");
    shows(&format!("{f}r: (F: {{ a: 2, b: 2 }}).w;"), "r", "true");
    let g = "G: { a: Int8, b: Int32, w: match a { ^b => 1, _ => 0 } };\n";
    shows(&format!("{g}r: (G: {{ a: 3, b: 3 }}).w;"), "r", "1");
    shows(&format!("{g}r: (G: {{ a: 3, b: 4 }}).w;"), "r", "0");
}

// ---------------------------------------------------------------- the one rule of patterns
//
// A name in a pattern is read when anything in scope says something about it, and is
// otherwise a new name for the part, narrowed by whatever else the pattern says about it.
// The same in a `match` arm, a `for`, a list or struct taken apart, and `is`.

#[test]
fn a_name_nothing_says_anything_about_names_the_part() {
    shows("x: match 3 { n => n + 1 };", "x", "4");
    shows("x: match [1, 2] { [a, b] => a + b };", "x", "3");
    shows("x: match ({ p: 7 }) { { p: q } => q };", "x", "7");
    shows("x: [n * 2 for n in [1, 2]];", "x", "[2, 4]");
    shows("x: [k for [k, _] in { a: 1, b: 2 }.fields];", "x", "[\"a\", \"b\"]");
    holds("ok: 3 is n;", "ok");
}

#[test]
fn a_name_something_says_something_about_is_read() {
    // a name of the file
    let f = "limit: 10;\n";
    shows(&format!("{f}x: match 10 {{ limit => 1, _ => 0 }};"), "x", "1");
    shows(&format!("{f}x: match 11 {{ limit => 1, _ => 0 }};"), "x", "0");
    // a field of the braces around
    shows("s: { k: Int32, v: match 4 { k => 1, _ => 0 } };\nx: (s: { k: 4 }).v;", "x", "1");
    // a name an outer pattern made
    shows("x: match [2, 2] { [a, b] => match b { a => \"same\", _ => \"other\" } };", "x", "\"same\"");
    shows("x: match [2, 3] { [a, b] => match b { a => \"same\", _ => \"other\" } };", "x", "\"other\"");
    // a set of the library and a tag
    shows("x: match \"s\" { Str => 1, _ => 0 };", "x", "1");
    shows("Odd: id;\nx: match Odd { Odd => 1, _ => 0 };", "x", "1");
    // in a `for`: a name of the file chooses the members
    shows("want: 2;\nx: [1 for want in [1, 2, 2]];", "x", "[1, 1]");
    // in `is`
    holds("limit: 10;\nok: not (3 is limit);", "ok");
}

#[test]
fn a_name_before_and_after_amp_follows_the_same_rule() {
    // new: names the part, narrowed
    shows("x: match 7 { n: Int => n + 1, _ => 0 };", "x", "8");
    // read: the part must be in the name's value and in the set
    shows("n: 7;\nx: match 7 { n: Int => 1, _ => 0 };", "x", "1");
    shows("n: 7;\nx: match 8 { n: Int => 1, _ => 0 };", "x", "0");
    // a set of the library before `:` is read like any other name
    shows("x: match 300 { Int8: > 0 => 1, _ => 0 };", "x", "0");
    shows("x: match 5 { Int8: > 0 => 1, _ => 0 };", "x", "1");
}

#[test]
fn a_name_said_twice_in_one_pattern_asks_for_equal_parts() {
    shows("x: match [1, 1] { [a, a] => \"pair\", _ => \"not\" };", "x", "\"pair\"");
    shows("x: match [1, 2] { [a, a] => \"pair\", _ => \"not\" };", "x", "\"not\"");
    shows("x: [a for [a, a] in [[1, 1], [1, 2], [3, 3]]];", "x", "[1, 3]");
    shows("x: match ({ p: 4, q: 4 }) { { p: v, q: v } => v, _ => 0 };", "x", "4");
    // two `in` parts: the second reads the first's name, and joins the walks
    shows("x: [k for [k, _] in { a: 1, b: 2 }.fields for [k, _] in { b: 3, c: 4 }.fields];", "x", "[\"b\"]");
}

#[test]
fn nested_patterns_read_the_names_outer_ones_made() {
    // the inner `for` reads `x`, made by the outer one
    shows("out: [[1 for x in [1, 2, 1]].len for x in [1, 2]];", "out", "[2, 1]");
    // a name of the file is in scope everywhere in it: the walk keeps the members equal to it
    shows("k: 2;\nout: [k for k in [1, 2, 2]];", "out", "[2, 2]");
    // a name an inner pattern makes is new only inside it
    shows("x: match 1 { a => [b * 10 + a for b in [1, 2]] };", "x", "[11, 21]");
}

#[test]
fn walking_a_struct_names_or_tests_the_field_and_its_value() {
    let p = "point: { x: 3, y: 4, label: \"p\" };\n";
    shows(&format!("{p}v: {{ fields[k for [k, w: Int] in point.fields]: w * 2 }};"), "v", "{ x: 6, y: 8 }");
    // `Int` is read: the fields whose value is in it
    shows(&format!("{p}v: [k for [k, Int] in point.fields];"), "v", "[\"x\", \"y\"]");
    // a text for the name: that field only
    shows(&format!("{p}v: [w for [\"y\", w] in point.fields];"), "v", "[4]");
    // rules are written with the same braces
    holds("Ints_i[k: r\".*_i\"]: Int;\nok: ({ a_i: 3 }) is Ints_i;", "ok");
}

#[test]
fn an_included_file_changes_what_a_pattern_reads_and_says_so() {
    let d = dir("pattern_lint");
    let lib = write(&d, "lib.graph", "item: 5;\n");
    let src = format!("include {lib};\nx: match 3 {{ item => 1, _ => 0 }};");
    let p = program(&src);
    assert_eq!(p.show("x").unwrap(), "0");
    let w = p.warnings();
    assert!(
        w.iter().any(|w| w.code == "W-PATTERN-READS" && w.message.contains("`item`")),
        "{w:?}"
    );
}

#[test]
fn a_name_before_a_colon_that_is_read_says_so() {
    // `a` is a name of the file (a set: a struct with a field to give), so in `a: Change` it
    // is read: the part must be in `a` and in `Change`, and nothing is named. The arm is not
    // taken for a `Change`, and the compiler says why.
    let src = "a: { element: Str };\nChange: { id, old: _ };\nx: match (Change: { old: 1 }) { a: Change => 1, _ => 0 };";
    let p = program(src);
    assert_eq!(p.show("x").unwrap(), "0");
    let w = p.warnings();
    let found = w.iter().find(|w| w.code == "W-PATTERN-READS").unwrap_or_else(|| panic!("not warned: {w:?}"));
    assert!(found.message.contains("before `:`"), "{}", found.message);
    assert!(found.help.as_deref().unwrap_or("").contains("`_: a: …`"), "{:?}", found.help);
    // a new name names the part, and the arm is taken
    shows("a: { element: Str };\nChange: { id, old: _ };\nx: match (Change: { old: 1 }) { changed: Change => changed.old, _ => 0 };", "x", "1");
    // testing against both on purpose: no warning
    let p = program("a: { element: Str };\nChange: { id, old: _ };\nx: match (Change: { old: 1 }) { _: a: Change => 1, _ => 0 };");
    assert!(!p.warnings().iter().any(|w| w.code == "W-PATTERN-READS"), "{:?}", p.warnings());
}

#[test]
fn a_name_of_the_file_that_is_one_value_read_in_a_pattern_says_so() {
    // a name of the program's own file that is one value: most likely meant as a new name
    let p = program("item: 5;\nx: match 3 { item => 1, _ => 0 };");
    let w = p.warnings();
    let found = w.iter().find(|w| w.code == "W-PATTERN-READS").expect("warned");
    assert!(found.message.contains("`item` of this file"), "{}", found.message);
    assert!(found.help.as_deref().unwrap_or("").contains("`== item`"), "{:?}", found.help);
    // the incident: a later top-level name turns the walk's new name into a test
    let p = program("xs: [name for name in [1, 2]];\nname: xs.len;");
    assert!(p.warnings().iter().any(|w| w.code == "W-PATTERN-READS" && w.message.contains("`name`")));
    // a name read inside its own definition
    let p = program("point: { x: 3, y: 4 };\nv: [v for [\"x\", v] in point.fields];");
    let w = p.warnings();
    assert!(
        w.iter().any(|w| w.code == "W-PATTERN-READS" && w.message.contains("being worked out")),
        "{w:?}"
    );
    // a set or a tag of the file is what a pattern tests against: no warning
    for src in [
        "Off: id;\nx: match 3 { Off => 1, _ => 0 };",
        "Small: Int: < 10;\nx: match 3 { Small => 1, _ => 0 };",
        "Point: { x: Int32 };\nx: match 3 { Point => 1, _ => 0 };",
        "Words: [Str; _];\nx: match 3 { Words => 1, _ => 0 };",
        // a kind of event: a struct with an id of its own (a door's `[Closed, Push]`)
        "Push: { id };\nx: match [Push] { [Push] => 1, _ => 0 };",
        "Push: { id };\nxs: [Push]; x: xs is [.., Push, ..];",
    ] {
        let p = program(src);
        assert!(!p.warnings().iter().any(|w| w.code == "W-PATTERN-READS"), "{src}: {:?}", p.warnings());
    }
    // testing against one value on purpose says so: no warning
    let p = program("item: 5;\nx: match 3 { == item => 1, _ => 0 };");
    assert!(!p.warnings().iter().any(|w| w.code == "W-PATTERN-READS"), "{:?}", p.warnings());
}

#[test]
fn walking_a_struct_by_a_written_name_takes_that_field() {
    // book, Walking with for, Structs: `[v for ["x", v] in point.fields]` is `[3]`
    shows("point: { x: 3, y: 4 };\nu: [v for [\"x\", v] in point.fields];", "u", "[3]");
    shows("point: { x: 3, y: 4 };\nu: [v * 2 for [\"y\", v] in point.fields];", "u", "[8]");
}

#[test]
fn a_pattern_that_can_never_match_does_not_build() {
    // the incident: `number` read (a struct of the library), never a `Number`
    let e = source("number: { text: Str };\nx: match 3 { number: Number => number, _ => 0 };")
        .evaluate()
        .err()
        .expect("refused");
    assert_eq!(e.code, "E-PATTERN-NEVER", "{e}");
    assert!(e.message.contains("`number`") && e.message.contains("`Number`"), "{e}");
    assert!(e.help.as_deref().unwrap_or("").contains("`number_`"), "{:?}", e.help);
    // the same for a name of the library, whatever its spelling
    let e = source("x: match 3 { numeral: Number => numeral, _ => 0 };").evaluate().err().expect("refused");
    assert_eq!(e.code, "E-PATTERN-NEVER", "{e}");
    // a `for` pattern and a destructuring alike
    let e = source("mode: \"fast\";\nxs: [0 for mode: Int in [1, 2]];").evaluate().err().expect("refused");
    assert_eq!(e.code, "E-PATTERN-NEVER", "{e}");
    let e = source("p: [1, 2];\nx: match p { [\"a\": Int, b] => b, _ => 0 };").evaluate().err().expect("refused");
    assert_eq!(e.code, "E-PATTERN-NEVER", "{e}");
    // a set written empty, after `is`
    let e = source("v: 5 is (Int8: > 200);").evaluate().err().expect("refused");
    assert_eq!(e.code, "E-PATTERN-NEVER", "{e}");
    // what can match somewhere builds: a field of the struct around may differ by place
    builds("s: { lim: Int32, w: match 3 { lim: > 0 => 1, _ => 0 } };");
    // the `_ => false` that `is` stands for never trips it
    shows("v: 5 is Int32;", "v", "true");
    shows("v: \"a\" is Str;", "v", "true");
    // the new name is the fix
    shows("x: match 3 { number_: Number => number_, _ => 0 };", "x", "3");
}

#[test]
fn a_new_name_one_slip_from_a_name_in_scope_is_a_warning() {
    let p = program("Missing: id;\nx: match 3 { Missign => 1 };");
    let w = p.warnings();
    let found = w.iter().find(|w| w.code == "W-PATTERN-NEW-NAME").expect("warned");
    assert!(found.message.contains("`Missign`"), "{}", found.message);
    assert!(found.help.as_deref().unwrap_or("").contains("`Missing`"), "{:?}", found.help);
    // the same whatever the spelling: a set's name too
    let p = program("small: Int: < 10;\nx: match 3 { smal => 1 };");
    assert!(p.warnings().iter().any(|w| w.code == "W-PATTERN-NEW-NAME"));
    // near a name of one value it is no slip (`word` beside `words`)
    let p = program("words: [\"a\"];\nx: match 3 { word => 1 };");
    assert!(p.warnings().is_empty(), "{:?}", p.warnings());
    // a new name the arm reads is meant (`name` beside the library's `Same`)
    let p = program("Missing: id;\nu: Str | Missing;\nx: { v: u, w: match v { Missing => \"\", name => name } };");
    assert!(p.warnings().is_empty(), "{:?}", p.warnings());
    // a new name near nothing is the usual thing
    let p = program("x: match 3 { n => n };");
    assert!(p.warnings().is_empty(), "{:?}", p.warnings());
}

#[test]
fn an_arm_that_can_never_be_taken_is_a_warning() {
    // `Int32` covers every value of `n`: the arm that names the rest is never taken
    let p = program("s: { n: Int32, v: match n { Int32 => 1, other => 2 } };");
    assert!(
        p.warnings().iter().any(|w| w.code == "W-ARM-NEVER"),
        "{:?}",
        p.warnings()
    );
}
