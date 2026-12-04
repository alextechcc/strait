//! Rules (chapter "Walking with for", page "Rules"): a rule over field names, `fields[k: S]: T`
//! in braces, writes no field, and says what any field with such a name is (OPEN_QUESTIONS 159).

use crate::support::*;

const RULES: &str = "Ints_i: { fields[k: r\".*_i\"]: Int };\n\
                     Deep: { fields[k: Str]: (Int: > 5) | Deep };\n";

#[test]
fn and_narrows_the_fields_that_are_there() {
    let src = format!("{RULES}bigger: Deep: {{ a: 6, b: {{ c: 7 }} }};");
    shows(&src, "bigger", "{ a: 6, b: { c: 7 } }");
    shows(&src, "bigger.b.c", "7");
    // names outside a regex rule are not about it
    let src = format!("{RULES}m: Ints_i: {{ n_i: 4, other: \"ok\" }};");
    shows(&src, "m", "{ n_i: 4, other: \"ok\" }");
}

#[test]
fn a_rule_writes_no_field() {
    shows(&format!("{RULES}n: [k for [k, _] in Deep.fields].len;"), "n", "0");
    shows(&format!("{RULES}n: [k for [k, _] in (Deep: {{ a: 9 }}).fields].len;"), "n", "1");
    // `.fields` leaves out what every struct has, `self`
    shows(&format!("{RULES}n: [k for [k, _] in Deep.fields];"), "n", "[]");
}

#[test]
fn a_field_a_rule_refuses_names_the_rule() {
    let e = source(&format!("{RULES}small: Deep: {{ a: 3 }};"))
        .evaluate()
        .err()
        .expect("`a` is not above 5");
    assert_eq!(e.code, "E-NEVER");
    assert!(
        e.message.contains("`small` is not `Deep`: its `a` is 3, but it needs to be in the set")
            && e.because.iter().any(|b| b.contains("`Deep` (line 2) says every member is")),
        "{}",
        e.text()
    );
    let e = source(&format!("{RULES}bad: Ints_i: {{ n_i: \"x\" }};"))
        .evaluate()
        .err()
        .expect("`n_i` is not an Int");
    assert!(
        e.message.contains("`bad` is not `Ints_i`: its `n_i` is \"x\", but it needs to be in the set `Int`")
            && e.because.iter().any(|b| b.contains(
                "`Ints_i` (line 1) says every member whose name is in `r\".*_i\"` is in the set `Int`"
            )),
        "{}",
        e.text()
    );
    // at any depth, through the rule mentioning itself
    does_not_build(&format!("{RULES}d: Deep: {{ a: 6, b: {{ c: 1 }} }};"));
    // and on computed fields
    does_not_build("Pos: { fields[k: Str]: > 0 };\np: Pos: { a: 1, b: a - 2 };");
}

#[test]
fn is_and_match_test_the_fields_that_are_there() {
    holds(&format!("{RULES}ok: ({{ a: 6, b: {{ c: 7 }} }}) is Deep;"), "ok");
    shows(&format!("{RULES}ok: ({{ a: 6, b: {{ c: 3 }} }}) is Deep;"), "ok", "false");
    shows(&format!("{RULES}ok: ({{ a: 6, b: \"x\" }}) is Deep;"), "ok", "false");
    holds(&format!("{RULES}ok: ({{ n_i: 2, q: \"s\" }}) is Ints_i;"), "ok");
    shows(&format!("{RULES}ok: ({{ n_i: \"2\" }}) is Ints_i;"), "ok", "false");
    // no field at all is in every rule
    holds(&format!("{RULES}ok: ({{}}) is Deep;"), "ok");
    let f = format!("{RULES}f: {{ v: _, w: match v {{ d: Deep => \"deep\", _ => \"not\" }} }};\n");
    shows(&format!("{f}x: (f: {{ v: {{ a: 9 }} }}).w;"), "x", "\"deep\"");
    shows(&format!("{f}x: (f: {{ v: {{ a: 1 }} }}).w;"), "x", "\"not\"");
}

#[test]
fn a_rule_mixes_with_written_fields_and_copies() {
    let src = format!("{RULES}r: {{ x: Str }}: Ints_i: {{ x: \"hi\", n_i: 4 }};");
    shows(&src, "r", "{ n_i: 4, x: \"hi\" }");
    let src = format!("{RULES}c: {{ x: Int32, ..Ints_i }};\nv: c: {{ x: 1, y_i: 2 }};");
    shows(&src, "v", "{ x: 1, y_i: 2 }");
    does_not_build(&format!("{RULES}c: {{ x: Int32, ..Ints_i }};\nv: c: {{ x: 1, y_i: \"s\" }};"));
    // a name in two rules is in both
    does_not_build(&format!("{RULES}v: Deep: Ints_i: {{ a_i: 4 }};"));
    shows(&format!("{RULES}v: (Deep: Ints_i: {{ a_i: 7 }}).a_i;"), "v", "7");
}

#[test]
fn what_a_rule_says_may_read_the_name() {
    shows(
        "Named: { fields[k: Str]: { name: k } };\nv: (Named: { a: { name: \"a\" } }).a.name;",
        "v",
        "\"a\"",
    );
    does_not_build("Named: { fields[k: Str]: { name: k } };\nv: Named: { a: { name: \"b\" } };");
}

#[test]
fn any_others_is_a_rule_that_says_nothing() {
    // question 49: `..` could be defined as a copy of this; recorded, not changed
    holds("Open: { fields[k: Str]: _ };\nok: ({ z: 1 }) is Open;", "ok");
}

#[test]
fn a_rule_is_written_as_a_pair_of_the_name_walked() {
    let e = source("R[\"x\" for k in Str]: Int;").evaluate().err().expect("refused");
    assert_eq!(e.code, "E-RULE");
    let e = source("R[k for k: \"a\" in Str]: Int;").evaluate().err().expect("refused");
    assert_eq!(e.code, "E-RULE");
    // over a set that can be listed, a walk after a name writes entries
    shows("R[k for k in in [\"a\", \"b\"]]: 0;", "R", "{ self[\"a\"]: 0, self[\"b\"]: 0 }");
}

#[test]
fn a_rule_used_for_every_value_deep() {
    // the shape of a rule over every member at any depth (the library's `type` rule will be
    // written this way): every member has `ok: true`, or is a struct of such members
    let src = "Checked: { fields[k: Str]: { ok: true } | Checked };\n";
    builds(&format!("{src}v: Checked: {{ a: {{ ok: true }}, b: {{ c: {{ ok: true }} }} }};"));
    // `:` gives fields (a struct says nothing of others, question 49): `{ c: 5 }` & `{ ok:
    // true }` is `{ c: 5, ok: true }`, so `:` refuses only a member that is no struct; `is`
    // asks of the members that are there
    does_not_build(&format!("{src}v: Checked: {{ a: {{ ok: true }}, b: 5 }};"));
    holds(&format!("{src}t: ({{ a: {{ ok: true }}, b: {{ c: {{ ok: true }} }} }}) is Checked;"), "t");
    shows(&format!("{src}t: ({{ a: {{ ok: true }}, b: {{ c: {{ ok: false }} }} }}) is Checked;"), "t", "false");
}

// ---------------------------------------------------------------- checked types (no module rule)

const SPAN: &str = "Span: Checked: { lo: Int32, hi: Int32, valid_if: lo <= hi };\n";

#[test]
fn a_struct_type_is_checked_by_its_valid_if() {
    // the prelude's `Checked` says `valid_if` is `true`; a type narrows it with its condition
    shows(&format!("{SPAN}s: Span: {{ lo: 2, hi: 9 }};"), "s.hi", "9");
    shows(&format!("{SPAN}s: Span: {{ lo: 2, hi: 9 }};"), "s.valid_if", "true");
    let e = source(&format!("{SPAN}t: Span: {{ lo: 9, hi: 2 }};"))
        .evaluate()
        .err()
        .expect("does not build");
    assert!(e.message.contains("`lo <= hi`"), "{e}");
    assert!(e.message.contains("`9 <= 2`, which is false"), "{e}");
    assert!(!e.message.contains("Sound"), "{e}");
}

#[test]
fn a_checked_struct_is_checked_at_any_depth() {
    does_not_build(&format!("{SPAN}w: {{ inner: {{ s: Span: {{ lo: 9, hi: 2 }} }} }};"));
    does_not_build(&format!("{SPAN}xs: [Span: {{ lo: 1, hi: 2 }}, Span: {{ lo: 9, hi: 2 }}];"));
    shows(&format!("{SPAN}w: {{ inner: {{ s: Span: {{ lo: 1, hi: 2 }} }} }};"), "w.inner.s.lo", "1");
}

#[test]
fn is_tests_the_check() {
    // a struct pattern asks for the fields it names, `valid_if` among them: a struct made
    // from `Span` has it; one written without it does not
    let src = format!("{SPAN}yes: (Span: {{ lo: 1, hi: 2 }}) is Span;\nno: ({{ lo: 1, hi: 2 }}) is Span;");
    shows(&src, "yes", "true");
    shows(&src, "no", "false");
}

#[test]
fn a_checked_type_built_on_another_keeps_both_checks() {
    // two `Checked` pieces have two copies of `valid_if`, which must agree: both `true`
    let src = format!("{SPAN}Small: Span: Checked: {{ valid_if: hi - lo <= 10 }};\n");
    shows(&format!("{src}s: Small: {{ lo: 2, hi: 9 }};"), "s.valid_if", "true");
    does_not_build(&format!("{src}s: Small: {{ lo: 9, hi: 2 }};"));
    does_not_build(&format!("{src}s: Small: {{ lo: 0, hi: 20 }};"));
}

#[test]
fn type_is_an_ordinary_name() {
    // no rule is about the spelling `type` (DESIGN_TYPES §5): a field so named is any value
    shows("s: { type: false };", "s.type", "false");
    shows("s: { type: 1 };", "s.type", "1");
    shows("ok: ({ valid_if: true }) is Checked;", "ok", "true");
    shows("ok: ({ valid_if: false }) is Checked;", "ok", "false");
}

#[test]
fn plain_values_and_structs_without_type_are_untouched() {
    shows("a: 3;", "a", "3");
    shows("p: { x: 1 };", "p.x", "1");
    // a misspelt field is an error
    fails("p: { x: 1 };\nq: p.y;", "q");
}

