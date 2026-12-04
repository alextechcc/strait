//! What a program that does not build is told. The book says where a program does not
//! build; these tests are about the error saying why, and what to write instead, for the
//! slips people bring from other languages (as Elm's and Rust's compilers do, and as CUE
//! names both values of a conflict with their places).

use super::support::source;

/// The error of a program that does not build.
#[track_caller]
fn error(src: &str) -> String {
    match source(src).evaluate() {
        Ok(_) => panic!("expected the program not to build\n--- program ---\n{src}"),
        Err(e) => format!("{}: {}", e.code, e.one_line()),
    }
}

/// Asserts that the error of `src` has every one of `parts` in it.
#[track_caller]
fn says(src: &str, parts: &[&str]) {
    let e = error(src);
    for p in parts {
        assert!(e.contains(p), "the error does not say `{p}`:\n{e}\n--- program ---\n{src}");
    }
}

// ---------------------------------------------------------------- habits of other languages

#[test]
fn equals_sign_in_a_statement() {
    says("a = 3;", &["E-SYNTAX", "found `=`", "`name: set;`"]);
    says("a: { x = 1 };", &["E-SYNTAX", "found `=`", "`name: set`"]);
}

#[test]
fn words_the_language_keeps_say_what_to_write() {
    says("x: if true then 1 else 2;", &["`if`", "`match"]);
    says("f: fn (x) => x + 1;", &["`fn`", "a rule", "`double[4]`"]);
    // a word with nothing to add keeps the plain message
    let e = error("x: match;");
    assert!(e.ends_with("cannot be a name"), "{e}");
}

#[test]
fn punctuation_of_other_languages() {
    says("a: !true;", &["found `!`", "`not x`"]);
    says("a: 2 ** 3;", &["found `*`", "no `**`"]);
    says("a: 3; b: a == 3 ? 1 : 2;", &["found `?`", "`match c { true => a, false => b }`"]);
    says("a: true && false;", &["`&&`", "`and`"]);
    says("a: true || false;", &["`||`", "`or`"]);
    says("a: { x: 1; y: 2 };", &["found `;`", "separated by `,`"]);
}

#[test]
fn a_text_that_cannot_be_read_says_why() {
    says("a: 'hello';", &["E-SYNTAX", "double quotes"]);
    says("a: [1, 2;", &["E-SYNTAX", "this `[` is never closed"]);
    says("a: (1 + 2];", &["this `]` closes the `(` opened on line 1"]);
    says("a: 1 + 2);", &["this `)` closes nothing"]);
    says("a: \"abc;", &["this text is never closed"]);
    // one character between single quotes is still not a text, but Rust reads it; a name
    // with a quote before it is a Rust lifetime: neither is taken for a text in quotes
    says("a: [1, 'x', 2;", &["this `[` is never closed"]);
}

// ---------------------------------------------------------------- names

#[test]
fn a_name_that_is_a_slip_of_another() {
    says("total: 3; b: totl + 1;", &["E-NAME", "`totl`", "did you mean `total`?"]);
    says("p: { width: 3, area: widht * 2 };", &["did you mean `width`?"]);
    says("xs: [1, 2]; ys: [y * 2 for x in xs];", &["did you mean `x`?"]);
    says("a: Int23;", &["did you mean `Int"]);
    says("a: Lisst;", &["did you mean `List`?"]);
    // two edits away and starting otherwise is another word, not a slip
    let e = error("a: point;");
    assert!(e.ends_with("nothing called `point` is here"), "{e}");
    // nothing close: nothing suggested
    let e = error("a: zzzzzz + 1;");
    assert!(e.ends_with("nothing called `zzzzzz` is here"), "{e}");
}

#[test]
fn another_languages_word_for_it() {
    says("a: null;", &["E-NAME", "`Int32 | None`"]);
    says("a: True;", &["`true` and `false`"]);
    says("a: String;", &["`Str`"]);
    says("a: i32;", &["`Int32`"]);
    says("a: double;", &["`F64`"]);
    // `self` builds inside braces; `this` is another language's word for it
    says("p: { w: 3, a: this.w };", &["a field is named directly", "the whole value is `self`"]);
    says("a: self;", &["E-NAME", "the whole value is `self`"]);
}

// ---------------------------------------------------------------- fields

#[test]
fn a_field_says_what_kind_of_value_lacks_it() {
    says("xs: [1, 2]; a: xs.colour;", &["E-NO-FIELD", "`xs` (a list)"]);
    says("s: \"abc\"; a: s.colour;", &["`s` (a text)"]);
    says("n: 3; a: n.colour;", &["`n` (a number)"]);
}

#[test]
fn another_languages_name_for_a_field() {
    says("xs: [1, 2]; a: xs.length;", &["field `length`", "`len`"]);
    says("xs: [1, 2]; a: xs.head;", &["`first`"]);
    says("xs: [1, 2]; a: xs.tail;", &["`rest`"]);
    says("xs: [1, 2]; a: xs.last;", &["`xs[xs.len - 1]`"]);
    says("xs: [1, 2]; a: xs.map;", &["`for`"]);
    says("xs: [1, 2]; a: xs.contains;", &["`x is in xs`"]);
    says("s: \"abc\"; a: s.length;", &["characters", "`len`"]);
    says("s: \"abc\"; a: s.uppercase;", &["did you mean `upper`?"]);
    says("s: \"abc\"; a: s[0];", &["this text", "`chars`"]);
    says("s: \"abc\"; a: s.starts_with;", &["`(starts_with: { text: s, this: \"ab\" }).value`"]);
    says("n: 3.5; a: n.to_string;", &["`display`"]);
    says("p: { x: 1 }; a: p.keys;", &["`[k for [k, _] in s.fields]`"]);
    // a field of texts asked of a number is a field it does not have, not one still to build
    says("n: 3.5; a: n.int;", &["E-NO-FIELD", "`floor`, `ceil` or `round`"]);
    says("n: 3.5f64; a: n.upper;", &["E-NO-FIELD"]);
}

// What kind of value lacks a field is what made it: a struct with fields called `first` and
// `rest` is a struct, and is told what a struct has (a list is what `Empty` or `Cons` made)
#[test]
fn a_struct_with_fields_called_first_and_rest_is_hinted_as_a_struct() {
    says("s: { first: 1, rest: 2 };\na: s.length;", &["`s` (a struct)", "a struct has no `len`"]);
    says("s: Cons: { first: 1, rest: [] };\na: s.length;", &["field `length`", "`len`"]);
}

// The hint is said once, by the read of the field the error names: the reads that reached it
// through other fields (`b.y` reading `a.z`) added theirs, each about its own value (`did you
// mean \`y\`?`), and a value that may have the field in another form was told to use the same
// name (`len`: "did you mean \`len\`?").
#[test]
fn a_missing_field_is_hinted_once() {
    let e = error("a: { x: 1 };\nb: { y: a.z };\nt: b.y;");
    assert!(e.contains("field `z`") && e.contains("help: did you mean `x`?"), "{e}");
    assert_eq!(e.matches("did you mean").count(), 1, "{e}");
    let e = error("a: { xs: [1, 2] };\nb: { y: a.xs.colour };\nt: b.y;");
    assert!(!e.contains("did you mean `y`"), "{e}");
}

#[test]
fn an_operator_a_kind_of_value_does_not_have() {
    says("a: \"x\" + \"y\";", &["`+` cannot work on `\"x\"`, a text", "no rule of `operators.add`", "f\"{a}{b}\""]);
    says("xs: [1]; a: xs + xs;", &["a list", "`[..xs, ..ys]`"]);
    says("p: { x: 1 }; a: p == p;", &["`operators.eq` has no rule for", "equal_by_fields[pair]"]);
}

// ---------------------------------------------------------------- why a value is empty

#[test]
fn statements_that_disagree_are_both_named() {
    says(
        "x: 3;\nx: 4;",
        &["E-NEVER", "`x` has no value", "said to be `3` (line 1) and also `4` (line 2)"],
    );
    says(
        "a: Int32;\na: > 0;\na: -3;",
        &["`-3` (line 3) is not in `> 0` (line 2)"],
    );
}

#[test]
fn two_sides_of_and_with_nothing_in_common() {
    says("a: Int8: 300;", &["`a` has no value", "`300` is not in `Int8`", "`Int8` is `Int: Within: { lo: -128, hi: 127 }` (prelude)"]);
    says("a: Int8: > 200;", &["`Int8` and `> 200` have nothing in common"]);
    says("a: (Int8: 300) + 1;", &["`Int8: 300` has no value for `+` to work on", "`300` is not in `Int8`"]);
}

#[test]
fn dividing_by_zero_is_said() {
    says("a: 5 / 0;", &["`a` has no value", "`5 / 0` divides by zero"]);
    says("z: 0; a: 5 % z;", &["`5 % 0` divides by zero"]);
}

#[test]
fn an_operator_with_no_answer_names_the_pair() {
    says("a: 3 == \"x\";", &["`operators.eq` has no rule for [3, \"x\"]"]);
    says(
        "P: { x: Int32 };\noperators.add[pair: { left: P, right: P }]: P: { x: pair.left.x + pair.right.x };\na: (P: { x: 1 }) + 1.5f64;",
        &["`operators.add` has no rule for"],
    );
    says("a: \"x\" < 3;", &["`operators.cmp` has no rule for"]);
}

#[test]
fn the_field_named_is_the_one_the_emptiness_starts_at() {
    // `area` is empty only because `w` is: `w` is named, with both of its statements
    says(
        "Room: { w: Int32, h: Int32, area: w * h };\nk: Room: { w: \"wide\", h: 4 };",
        &["`Room` says `w` is `Int32`, and `\"wide\"` is not in it", "what is on the right may only narrow `w`"],
    );
    // two pieces of one definition are not a `:`: the emptiness is named as before
    says(
        "Room: { w: Int32, h: Int32, area: w * h };\nk: Room;\nk: { w: \"wide\", h: 4 };",
        &["`k.w` has no value", "`k.area` has no value because `k.w` has none"],
    );
    says(
        "T: { a: Int8: 300, b: a + 1, c: b * 2 };",
        &["`T.a` has no value", "`300` is not in `Int8`"],
    );
    says("p: { x: 1, x: 2 };", &["`p.x` has no value", "`1` (line 1)", "`2` (line 1)"]);
    // pieces of one definition
    says(
        "Room: { w: Int32, h: Int32 };\nRoom: { h: Str };",
        &["`Room.h` has no value", "`Int32` (line 1)", "`Str` (line 2)"],
    );
}

// ---------------------------------------------------------------- the values that decided it

#[test]
fn a_check_that_is_false_names_the_condition_and_the_values() {
    says(
        "Positive: Checked: { value: Int32, valid_if: value > 0 };\nmy_number: Positive: { value: -1 };",
        &[
            "`my_number`",
            "`value > 0`",
            "`-1 > 0`, which is false",
            "it needs to be in the set `true`",
        ],
    );
    // a rule of the program is named by its definition, at any depth of the value
    says(
        "Deep: { fields[k: Str]: (Int: > 5) | Deep };\nsmall: Deep: { a: 3 };",
        &["`small` is not `Deep`", "its `a` is 3", "the set `(Int: > 5) | Deep`"],
    );
}

#[test]
fn a_condition_that_does_not_hold_is_said_with_its_values() {
    says(
        "limit: 10;\nused: 12;\nused <= limit: true;",
        &["the condition `used <= limit: true` does not hold", "`used <= limit` is `12 <= 10`, which is false"],
    );
    says(
        "S: { lo: Int32, hi: Int32, lo <= hi: true };\ns: S: { lo: 9, hi: 2 };",
        &["`s` has no value: its condition `lo <= hi: true` does not hold", "`9 <= 2`", "written on line 1"],
    );
}

#[test]
fn a_value_outside_a_set_names_the_set_and_what_it_is() {
    says(
        "a: Int8;\na: 300;",
        &["`300` (line 2) is not in `Int8` (line 1)", "`Int8` is `Int: Within: { lo: -128, hi: 127 }` (prelude)"],
    );
    says(
        "a: Int32: 2000000000;\nb: Int32: a + a;",
        &["`a + a` is `2000000000 + 2000000000`, that is 4000000000, which is not in `Int32`"],
    );
    says(
        "limit: 10;\n[limit, x]: [11, 2];",
        &["the pattern `[limit, x]` (line 2) gives it `11`, which is not `10` (line 1)"],
    );
}

#[test]
fn an_operator_names_the_values_it_cannot_work_on() {
    says("v: 1 + \"a\";", &["`+` cannot work on `\"a\"`, a text", "help: texts are put together"]);
    says("a: 3 == \"x\";", &["`3 == \"x\"` has none"]);
}

#[test]
fn a_match_says_the_value_no_arm_fits() {
    says("v: match 5 { 0 => 1, 1 => 2 };", &["no arm of this `match` fits the value `5`", "help: add an arm"]);
    says(
        "f: { x: Int32, value: match x { 0 => 1, 1 => 2 } };",
        &["do not cover everything `x` could be", "`x` is in `Int32`"],
    );
}

#[test]
fn every_error_is_rendered_with_its_line_and_a_caret() {
    let src = "total: 3;\nb: totl + 1;\n";
    let e = source(src).evaluate().err().expect("does not build");
    assert_eq!(
        e.render(Some("p.graph"), Some(src)),
        "error[E-NAME]: nothing called `totl` is here\n --> p.graph:2:4\n  |\n2 | b: totl + 1;\n  |    ^^^^\n  = help: did you mean `total`?\n"
    );
}
