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
        Err(e) => format!("{}: {}", e.code, e.message),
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
    says("f: fn (x) => x + 1;", &["`fn`", "computed", "`&`"]);
    says("type: 3;", &["`type`", "`Name: set;`"]);
    // a word with nothing to add keeps the plain message
    let e = error("match: 3;");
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
    says("a: f64;", &["`Float64`"]);
    says("p: { w: 3, a: self.w };", &["no name for itself"]);
}

// ---------------------------------------------------------------- fields

#[test]
fn a_field_says_what_kind_of_value_lacks_it() {
    says("xs: [1, 2]; a: xs.colour;", &["E-NO-FIELD", "this list"]);
    says("s: \"abc\"; a: s.colour;", &["this text"]);
    says("n: 3; a: n.colour;", &["this number"]);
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
    says("s: \"abc\"; a: s.starts_with;", &["`(starts_with & { text: s, this: \"ab\" }).value`"]);
    says("n: 3.5; a: n.to_string;", &["`display`"]);
    says("p: { x: 1 }; a: p.keys;", &["`[k for [k, _] in s.fields]`"]);
    // a field of texts asked of a number is a field it does not have, not one still to build
    says("n: 3.5; a: n.int;", &["E-NO-FIELD", "`floor`, `ceil` or `round`"]);
    says("n: 3.5.float; a: n.upper;", &["E-NO-FIELD"]);
}

// The hint is said once, by the read of the field the error names: the reads that reached it
// through other fields (`b.y` reading `a.z`) added theirs, each about its own value (`did you
// mean \`y\`?`), and a value that may have the field in another form was told to use the same
// name (`len`: "did you mean \`len\`?").
#[test]
fn a_missing_field_is_hinted_once() {
    let e = error("a: { x: 1 };\nb: { y: a.z };\nt: b.y;");
    assert!(e.contains("field `z`: did you mean `x`?"), "{e}");
    assert_eq!(e.matches("did you mean").count(), 1, "{e}");
    let e = error("a: { xs: [1, 2] };\nb: { y: a.xs.colour };\nt: b.y;");
    assert!(!e.contains("did you mean `y`"), "{e}");
}

#[test]
fn an_operator_a_kind_of_value_does_not_have() {
    says("a: \"x\" + \"y\";", &["a text is not known to have the field `add`", "f\"{a}{b}\""]);
    says("xs: [1]; a: xs + xs;", &["a list", "`[..xs, ..ys]`"]);
    says("p: { x: 1 }; a: p == p;", &["`eq`", "`..by_fields`"]);
}

// ---------------------------------------------------------------- why a value is empty

#[test]
fn statements_that_disagree_are_both_named() {
    says(
        "x: 3;\nx: 4;",
        &["E-NEVER", "`x` has no value", "nothing in common", "`3` (line 1)", "`4` (line 2)"],
    );
    says(
        "a: Int32;\na: > 0;\na: -3;",
        &["`Int32` (line 1)", "`> 0` (line 2)", "`-3` (line 3)"],
    );
}

#[test]
fn two_sides_of_and_with_nothing_in_common() {
    says("a: Int8 & 300;", &["`a` has no value", "`Int8` and `300` have nothing in common"]);
    says("a: Int8 & > 200;", &["`Int8` and `> 200` have nothing in common"]);
    says("a: (Int8 & 300) + 1;", &["`Int8 & 300` has no value for `+` to work on", "`Int8` and `300`"]);
}

#[test]
fn dividing_by_zero_is_said() {
    says("a: 5 / 0;", &["`a` has no value", "dividing by zero"]);
    says("z: 0; a: 5 % z;", &["dividing by zero"]);
}

#[test]
fn an_operator_with_no_answer_names_the_pair() {
    says("a: 3 == \"x\";", &["neither side's `eq` has a value for [3, \"x\"]"]);
    says("a: 1.5.float32 + 1.5.float;", &["neither side's `add` has a value for"]);
    says("a: \"x\" < 3;", &["neither side's `cmp` has a value for"]);
}

#[test]
fn the_field_named_is_the_one_the_emptiness_starts_at() {
    // `area` is empty only because `w` is: `w` is named, with both of its statements
    says(
        "Room: { w: Int32, h: Int32, area: w * h };\nk: Room & { w: \"wide\", h: 4 };",
        &["in `k`, the field `w` has no value", "`Int32` (line 1)", "`\"wide\"` (line 2)"],
    );
    says(
        "T: { a: Int8 & 300, b: a + 1, c: b * 2 };",
        &["in `T`, the field `a` has no value"],
    );
    says("p: { x: 1, x: 2 };", &["the field `x`", "`1` (line 1)", "`2` (line 1)"]);
    // pieces of one definition
    says(
        "Room: { w: Int32, h: Int32 };\nRoom: { h: Str };",
        &["the field `h`", "`Int32` (line 1)", "`Str` (line 2)"],
    );
}
