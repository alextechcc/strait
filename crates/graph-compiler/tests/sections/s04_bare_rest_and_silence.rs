//! Lists: a bare `..` in brackets is any rest (`[e, ..]` is `[e, .._]`), and `[e..]` in a
//! pattern is warned about (`W-RANGE-MEMBER`). When a program does not build: a
//! `// silence: W-…` comment at the end of a line silences those warnings for that line, and
//! one that silences nothing is warned about (`W-SILENCE-UNUSED`).

use super::support::*;

fn warnings(src: &str) -> Vec<String> {
    program(src).warnings().iter().map(|w| format!("{} (line {}): {}", w.code, w.line(), w.message)).collect()
}

fn codes(src: &str) -> Vec<&'static str> {
    program(src).warnings().iter().map(|w| w.code).collect()
}

// ---------------------------------------------------------------- a bare `..`

#[test]
fn a_bare_rest_is_any_rest() {
    shows("x: match [7, 8, 9] { [e, ..] => e, [] => 0 };", "x", "7");
    shows("x: match [7, 8, 9] { [b, a, ..] => b - a, _ => 0 };", "x", "-1");
    shows("x: match [7] { [b, a, ..] => b - a, _ => 0 };", "x", "0");
    shows("x: match [] { [e, ..] => e, [] => 0 };", "x", "0");
    shows("x: match [1, 2, 3] { [a, .., b] => a + b, _ => 0 };", "x", "4");
    holds("ok: [1, 2] is [..];", "ok");
    holds("ok: [] is [..];", "ok");
}

#[test]
fn a_bare_rest_on_both_sides_is_some_member() {
    let kinds = "Delete: id;\nToggle: id;\n";
    holds(&format!("{kinds}ok: [Toggle, Delete, Toggle] is [.., Delete, ..];"), "ok");
    shows(&format!("{kinds}x: [Toggle, Toggle] is [.., Delete, ..];"), "x", "false");
    holds("ok: [5, 0, 6] is [.., 0, ..];", "ok");
}

#[test]
fn a_bare_rest_is_the_same_as_rest_any() {
    for (bare, written) in [
        ("[e, ..]", "[e, .._]"),
        ("[.., 0, ..]", "[.._, 0, .._]"),
        ("[a, .., b]", "[a, .._, b]"),
        ("[..]", "[.._]"),
    ] {
        let a = graph_syntax::book::parse_expr_str(bare).unwrap().to_string();
        let b = graph_syntax::book::parse_expr_str(written).unwrap().to_string();
        assert_eq!(a, b, "{bare} and {written}");
    }
    // and it is written back bare
    let shown = graph_syntax::book::parse_expr_str("[e, .._]").unwrap().to_string();
    assert_eq!(shown, "[e, ..]");
}

#[test]
fn a_bare_rest_in_a_set_of_lists() {
    // a set is a pattern: `[Str, ..]` is the lists that start with a text
    holds("ok: [\"a\", 1] is [Str, ..];", "ok");
    shows("x: [1, \"a\"] is [Str, ..];", "x", "false");
    shows("Starts: [Str, ..];\nx: [\"a\", 2, 3]: Starts;\nn: x.len;", "n", "3");
}

#[test]
fn a_bare_rest_names_nothing() {
    // `[..a, ..b]` cuts a list in more than one way and does not build where it names; two
    // bare rests name nothing, so some way to fit is enough
    holds("ok: [1, 2, 3] is [.., ..];", "ok");
    does_not_build("x: match [1, 2, 3] { [..a, ..b] => a, _ => [] };");
}

#[test]
fn a_bare_rest_in_a_statement_left() {
    shows("[head, ..]: [4, 5, 6];\nh: head;", "h", "4");
}

// ---------------------------------------------------------------- `[e..]` in a pattern

#[test]
fn a_range_member_is_warned_about() {
    let src = "low: 3;\nx: match [5, 9] { [low..] => 1, _ => 0 };";
    let w = program(src).warnings();
    let w = w.iter().find(|w| w.code == "W-RANGE-MEMBER").expect("warned");
    assert_eq!(w.line(), 2);
    assert!(w.message.contains("`low..`"), "{}", w.message);
    assert!(w.help.as_deref().unwrap().contains("`low, ..`"), "{:?}", w.help);
    let fix = w.fix.as_ref().expect("a fix");
    assert_eq!(fix.text, "low, ..");
    // it is a list of one member, at least `low`: [5, 9] has two
    shows(src, "x", "0");
    shows("low: 3;\nx: match [5] { [low..] => 1, _ => 0 };", "x", "1");
}

#[test]
fn a_range_member_is_warned_about_wherever_a_pattern_is() {
    let w = |src: &str| codes(src).contains(&"W-RANGE-MEMBER");
    assert!(w("a: 1;\nx: [4] is [a..];"));
    assert!(w("a: 1;\nx: [b for [b, a..] in [[1, 2]]];"));
    assert!(w("a: 1;\n[b, a..]: [1, 2];"));
    assert!(w("a: 1;\nT: { x: match [1] { [a..] => 1, _ => 0 } };\ny: T.x;"));
    assert!(w("a: 1;\nx: match [1, 2] { [.., a..] => 1, _ => 0 };"));
    // not a range in a list pattern: no warning
    assert!(!w("a: 1;\nx: match [1, 2] { [b, ..] => b, _ => 0 };"));
    assert!(!w("a: 1;\nx: [a..];"));
    assert!(!w("a: 1;\nx: match 4 { a.. => 1, _ => 0 };"));
    // one member in the range, said so
    assert!(!w("a: 1;\nx: match [4] { [_: a..] => 1, _ => 0 };"));
}

#[test]
fn a_range_member_whose_start_is_not_defined_says_so_in_the_error() {
    let e = source("x: match [5, 9] { [e..] => e, _ => 0 };").evaluate().err().expect("does not build");
    let all = e.text();
    assert!(all.contains("W-RANGE-MEMBER") && all.contains("`e, ..`"), "{all}");
}

// ---------------------------------------------------------------- `// silence:`

const RANGE: &str = "low: 3;\nx: match [5] { [low..] => 1, _ => 0 };";

#[test]
fn a_silence_comment_silences_the_warning_on_its_line() {
    assert!(codes(RANGE).contains(&"W-RANGE-MEMBER"));
    let silenced = "low: 3;\nx: match [5] { [low..] => 1, _ => 0 };  // silence: W-RANGE-MEMBER\n";
    assert_eq!(warnings(silenced), Vec::<String>::new());
    // the comment means nothing else: the value is the same
    shows(silenced, "x", "1");
}

#[test]
fn a_silence_comment_inside_braces_and_several_ids() {
    let src = "low: 3;\nT: {\n    x: match [5] { [low..] => 1, _ => 0 },   // silence: W-RANGE-MEMBER, W-UNUSED\n};\n";
    let w = warnings(src);
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].starts_with("W-SILENCE-UNUSED (line 3)") && w[0].contains("`W-UNUSED` is not given on this line"), "{w:?}");
}

#[test]
fn a_silence_comment_silences_only_its_own_line() {
    let src = "low: 3;  // silence: W-RANGE-MEMBER\nx: match [5] { [low..] => 1, _ => 0 };\n";
    let c = codes(src);
    assert!(c.contains(&"W-RANGE-MEMBER") && c.contains(&"W-SILENCE-UNUSED"), "{c:?}");
}

#[test]
fn a_silence_comment_silences_only_the_ids_it_names() {
    let src = "low: 3;\nx: match [5] { [low..] => 1, _ => 0 };  // silence: W-UNUSED\n";
    let c = codes(src);
    assert!(c.contains(&"W-RANGE-MEMBER") && c.contains(&"W-SILENCE-UNUSED"), "{c:?}");
}

#[test]
fn a_silence_comment_that_silences_nothing_is_warned_about() {
    let w = warnings("a: 1;  // silence: W-NOT-A-WARNING\n");
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].contains("`W-NOT-A-WARNING` is not a warning the compiler gives"), "{w:?}");
    let p = program("a: 1;  // silence: W-RANGE-MEMBR\n");
    assert_eq!(p.warnings()[0].help.as_deref(), Some("did you mean `W-RANGE-MEMBER`?"));
    let e = program("a: 1;  // silence: E-NEVER\n").warnings();
    assert!(e[0].because.iter().any(|b| b.contains("an error cannot be silenced")), "{e:?}");
    let none = warnings("a: 1;  // silence:\n");
    assert!(none[0].contains("names no warning"), "{none:?}");
    let alone = warnings("a: 1;\n// silence: W-UNUSED\nb: 2;\n");
    assert!(alone[0].contains("on a line of its own"), "{alone:?}");
}

#[test]
fn a_plain_comment_or_a_text_is_not_a_silence() {
    assert_eq!(warnings("a: \"// silence: W-UNUSED\";\nb: 1;  // silenced: W-UNUSED\n"), Vec::<String>::new());
}

#[test]
fn every_warning_the_compiler_writes_is_listed() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut seen = std::collections::BTreeSet::new();
    let mut stack = vec![dir];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
                let text = std::fs::read_to_string(&p).unwrap();
                for (at, _) in text.match_indices("\"W-") {
                    let code: String = text[at + 1..].chars().take_while(|c| c.is_ascii_uppercase() || *c == '-').collect();
                    if code.len() > 2 {
                        seen.insert(code);
                    }
                }
            }
        }
    }
    let listed: Vec<&str> = graph_compiler::book::silence::WARNINGS.iter().map(|(w, _)| *w).collect();
    for code in &seen {
        assert!(listed.contains(&code.as_str()), "{code} is not in silence::WARNINGS");
    }
    assert!(seen.len() >= 8, "{seen:?}");
}
