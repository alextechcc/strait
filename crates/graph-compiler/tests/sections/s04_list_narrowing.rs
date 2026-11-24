//! Section 4, "Lists": "`:` works position by position, because it works field by field".
//! `[p; _]` is the set `R: [] | [p, ..R]` ("Again and again"), and "the rules that hold for
//! `[p, p, p]` hold for `[p; 3]`", so a list narrowed by a set of lists, whatever count it is
//! written with, has each member narrowed by the member set: fields may be given a few at a
//! time (section 3, "Combining"). `is` stays membership. OPEN_QUESTIONS 81.

use crate::support::*;

const P: &str = "author: 3;\nP: { user: author, text: Str };\nCs: [] | [P, ..Cs];\n";

/// The sets of lists that hold a list of `n` members of `P`, each written another way.
fn forms(n: usize) -> Vec<String> {
    let mut f = vec![
        "[P; _]".to_string(),
        "[P; <= 3]".to_string(),
        format!("[P; {n}]"),
        format!("[{}]", vec!["P"; n].join(", ")),
        "Cs".to_string(),
        "[P, ..[P; _]]".to_string(),
        "[..[P; _]]".to_string(),
    ];
    if n == 0 {
        f.retain(|s| s != "[P, ..[P; _]]");
    }
    f
}

/// The error of a program that does not build.
fn error(src: &str) -> String {
    match source(src).evaluate() {
        Ok(p) => match p.show("x") {
            Ok(v) => panic!("expected no value, got `{v}`\n--- program ---\n{src}"),
            Err(e) => format!("{}: {}", e.code, e.one_line()),
        },
        Err(e) => format!("{}: {}", e.code, e.one_line()),
    }
}

#[test]
fn every_form_narrows_each_member() {
    for f in forms(1) {
        let src = format!("{P}x: {f};\nx: [{{ text: \"a\" }}];");
        shows(&src, "x", "[{ text: \"a\", user: 3 }]");
        // what the compiler knows of `x` is the value: static and dynamic agree
        assert_eq!(type_of(&src, "x"), "[{ text: \"a\", user: 3 }]", "`{f}`");
        shows(&format!("{}\nasked: x[0].user;", src), "asked", "3");
        shows(&src, "x.len", "1");
    }
    for f in forms(2) {
        let src = format!("{P}x: {f};\nx: [{{ text: \"a\" }}, {{ text: \"b\" }}];");
        shows(&src, "x", "[{ text: \"a\", user: 3 }, { text: \"b\", user: 3 }]");
        shows(&format!("{}\nasked: x[1].user;", src), "asked", "3");
        shows(&src, "x.len", "2");
    }
    // either order of the statements
    shows(
        &format!("{P}x: [{{ text: \"a\" }}];\nx: [P; _];"),
        "x",
        "[{ text: \"a\", user: 3 }]",
    );
    // and written with `:` in one statement
    shows(&format!("{P}x: [P; _]: [{{ text: \"a\" }}];\nasked: x[0].user;"), "asked", "3");
    for f in forms(0) {
        shows(&format!("{P}x: {f};\nx: [];"), "x", "[]");
    }
}

#[test]
fn a_member_that_disagrees_is_refused_at_that_member_by_every_form() {
    let mut said = Vec::new();
    for f in forms(1) {
        let src = format!("{P}x: {f};\nx: [{{ text: \"a\", user: 4 }}];");
        let e = error(&src);
        for part in ["E-NEVER", "`x[0].user` has no value", "said to be", "`author` (line 2)", "`4` (line 5)"] {
            assert!(e.contains(part), "`{f}`: the error does not say `{part}`:\n{e}");
        }
        said.push((f, e));
    }
    // every form gives the same message
    for (f, e) in &said[1..] {
        assert_eq!(e, &said[0].1, "`{f}` and `{}` refuse differently", said[0].0);
    }
    // a member that is no `P` at all
    for f in forms(1) {
        fails(&format!("{P}x: {f};\nx: [5];"), "x");
    }
}

#[test]
fn a_count_still_counts() {
    fails(&format!("{P}x: [P; <= 3];\nx: [{{ text: \"a\" }}, {{ text: \"b\" }}, {{ text: \"c\" }}, {{ text: \"d\" }}];"), "x");
    fails(&format!("{P}x: [P, ..[P; _]];\nx: [];"), "x");
    fails(&format!("{P}x: [P; 2];\nx: [{{ text: \"a\" }}];"), "x");
}

#[test]
fn is_stays_membership() {
    for f in forms(1) {
        shows(&format!("{P}ok: [{{ text: \"a\" }}] is {f};"), "ok", "false");
        shows(&format!("{P}ok: [{{ text: \"a\", user: 3 }}] is {f};"), "ok", "true");
    }
}

#[test]
fn a_field_that_is_a_list_set() {
    let src = format!(
        "{P}T: {{ comments: [P; _] }};\nt: T: {{ comments: [{{ text: \"a\" }}] }};"
    );
    shows(&format!("{src}\nasked: t.comments[0].user;"), "asked", "3");
    shows(&src, "t.comments", "[{ text: \"a\", user: 3 }]");
}

#[test]
fn a_list_from_a_walk() {
    let src = format!("{P}x: [P; _];\nx: [{{ text: t }} for t in [\"a\", \"b\"]];");
    shows(&src, "x", "[{ text: \"a\", user: 3 }, { text: \"b\", user: 3 }]");
}

#[test]
fn computed_fields_are_worked_out_for_each_member() {
    let src = "Line: { w: Int, h: Int, area: w * h };\nrooms: [Line; _];\nrooms: [{ w: 3, h: 4 }];";
    shows(&format!("{}\nasked: rooms[0].area;", src), "asked", "12");
    let src = "Line: { w: Int, h: Int, area: w * h };\nrooms: [Line; <= 3];\nrooms: [{ w: 3, h: 4 }, { w: 1, h: 2 }];";
    shows(&format!("{}\nasked: rooms[1].area;", src), "asked", "2");
}

#[test]
fn a_rest_that_is_a_set_of_lists_is_narrowed() {
    let src = format!("{P}sp: [P, ..[P; _]];\nsp: [{{ text: \"a\" }}, {{ text: \"b\" }}];");
    shows(&src, "sp", "[{ text: \"a\", user: 3 }, { text: \"b\", user: 3 }]");
    shows(&src, "sp.len", "2");
    shows(&format!("{}\nasked: sp[0].user;", src), "asked", "3");
    shows(&format!("{}\nasked: sp[1].user;", src), "asked", "3");
    // where the rest has nothing in common, the statement has no value, where it is written
    does_not_build(&format!("{P}sp: [P, ..[P; _]];\nsp: [{{ text: \"a\" }}, 5];"));
    does_not_build(&format!("{P}sp: [..[P; _]];\nsp: [5];"));
}

#[test]
fn a_repeating_group_narrows_each_copy() {
    let src = format!("{P}x: [P, Str; _];\nx: [{{ text: \"a\" }}, \"b\", {{ text: \"c\" }}, \"d\"];");
    shows(&src, "x", "[{ text: \"a\", user: 3 }, \"b\", { text: \"c\", user: 3 }, \"d\"]");
    fails(&format!("{P}x: [P, Str; _];\nx: [{{ text: \"a\" }}, \"b\", {{ text: \"c\" }}];"), "x");
    // parts written with `..` before the end
    let src = format!("{P}x: [..[P; _], Str];\nx: [{{ text: \"a\" }}, {{ text: \"b\" }}, \"c\"];");
    shows(&src, "x", "[{ text: \"a\", user: 3 }, { text: \"b\", user: 3 }, \"c\"]");
}
