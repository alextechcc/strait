//! Names, scopes and self-reference (design analysis, Part B; decided): `^name`, the `{ name }`
//! shorthand, `name: _` for a field the other side of `:` brings, pieces, files as scopes of
//! their own, and a library with no helper fields (book sections 3, 4, 10 and 12).

use crate::support::*;
use std::path::PathBuf;

/// A directory of its own for this test's files.
fn dir(test: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("graph-names-{}-{test}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn write(d: &PathBuf, name: &str, text: &str) -> String {
    let p = d.join(name);
    std::fs::write(&p, text).unwrap();
    format!("{:?}", p.display().to_string())
}

// ---------------------------------------------------------------- `^name`

#[test]
fn caret_names_the_hidden_outer_name() {
    // `{ n: ^n - 1 }` is one less than the `n` outside the braces
    shows("n: 3;\nd: { n: ^n - 1 };\nv: d.n;", "v", "2");
    // through several braces: the one the nearest hides, not "one pair of braces out"
    shows(
        "s: { k: Int32, inner: { k: { deeper: ^k + 1 } } };\nv: (s: { k: 4 }).inner.k.deeper;",
        "v",
        "5",
    );
    // `^^` skips two
    shows(
        "k: 1;\ns: { k: 2, t: { k: 3, a: ^k, b: ^^k } };\nv: s.t.a;\nw: s.t.b;",
        "v",
        "2",
    );
    shows(
        "k: 1;\ns: { k: 2, t: { k: 3, a: ^k, b: ^^k } };\nw: s.t.b;",
        "w",
        "1",
    );
    // a library name the program hides is still there, one out
    shows(
        "join: 5;\nv: (^join: { parts: [\"a\", \"b\"], by: \"-\" }).text;",
        "v",
        "\"a-b\"",
    );
}

#[test]
fn caret_with_nothing_hidden_does_not_build() {
    does_not_build("n: 3;\ne: ^n;");
    does_not_build("e: { x: ^x };");
}

#[test]
fn caret_in_a_pattern_tests_against_the_name() {
    // `a is ^b` asks whether `a` is `b`'s value; `a is b` would make a new name
    let f = "F: { a: Int8, b: Int32, w: a is ^b };\n";
    shows(&format!("{f}v: (F: {{ a: 1, b: 2 }}).w;"), "v", "false");
    shows(&format!("{f}v: (F: {{ a: 2, b: 2 }}).w;"), "v", "true");
}

// ---------------------------------------------------------------- `{ name }`

#[test]
fn shorthand_field_takes_the_outer_name() {
    let src = "box: { v: Int32, r: v + 1 };\nouter: { v: Int32, out: (box: { v }).r };\n";
    shows(&format!("{src}a: (outer: {{ v: 4 }}).out;"), "a", "5");
    // the same as `v: ^v`
    shows(
        "box: { v: Int32, r: v + 1 };\nouter: { v: Int32, out: (box: { v: ^v }).r };\na: (outer: { v: 4 }).out;",
        "a",
        "5",
    );
    // `v: v` would be the field mentioning itself, which gives `box` nothing
    does_not_build(
        "box: { v: Int32, r: v + 1 };\nouter: { v: Int32, out: (box: { v: v }).r };\na: (outer: { v: 4 }).out;",
    );
}

#[test]
fn shorthand_in_a_pattern_names_the_field() {
    shows("p: { x: 1, y: 2 };\n{ x }: p;\nv: x;", "v", "1");
    shows(
        "p: { x: 1, y: 2 };\nv: match p { { y } => y + 10 };",
        "v",
        "12",
    );
}

#[test]
fn counter_with_caret_count() {
    // inside the braces of `next`, `count` is `next.count`; `^count` is the `count` outside
    let counter = "counter: { count: Int32, step: Int8,
    next: { count: Int32: match ^count + step { s: Int32 => s, _ => 0 } },
    big:  next.count > 5 };\n";
    shows(
        &format!("{counter}v: (counter: {{ count: 3, step: 2 }}).next.count;"),
        "v",
        "5",
    );
    shows(
        &format!("{counter}v: (counter: {{ count: 3, step: 4 }}).big;"),
        "v",
        "true",
    );
}

// ---------------------------------------------------------------- `name: _`, pieces

#[test]
fn a_field_of_the_left_of_colon_is_a_name_in_the_braces() {
    let s = "S: { k: Int32, a: k };\n";
    // the left's `k` is a name of these braces: this value's `k`
    shows(
        &format!("{s}R: S: {{ b: k }};\nv: (R: {{ k: 3 }}).b;"),
        "v",
        "3",
    );
    // a path is the set of every S's `k`, not this value's
    shows(
        &format!("{s}R: S: {{ b: S.k }};\nv: (R: {{ k: 3 }}).b is Int32;"),
        "v",
        "true",
    );
    // a field another statement's `:` brings is not a name here: only this `:`'s left
    does_not_build(&format!("{s}R: S: {{ c: 1 }};\nR: {{ b: k }};"));
    // nor in the braces on the left of the `:`
    does_not_build(&format!("{s}R: {{ b: k }}: S;"));
}

#[test]
fn pieces_narrow_a_copied_field() {
    let a = "A: { x: 1 };\n";
    // a piece narrows what another piece copied, it does not replace it
    does_not_build(&format!("{a}B: {{ ..A }};\nB: {{ x: 2 }};"));
    shows(
        &format!("{a}B: {{ ..A }};\nB: {{ x: 1 }};\nv: B.x;"),
        "v",
        "1",
    );
    // a piece sees the fields another piece copied
    shows(
        &format!("{a}B: {{ ..A }};\nB: {{ y: x + 1 }};\nv: B.y;"),
        "v",
        "2",
    );
}

// ---------------------------------------------------------------- files

#[test]
fn an_included_file_is_its_own_scope() {
    let d = dir("own_scope");
    let lib = write(
        &d,
        "lib.graph",
        "keep: { xs: [Int; _], out: [n for n in xs] };\nlimit: 10;\nok: { v: Int, fine: v < limit };\n",
    );
    // the program's `n: 5` does not capture the file's pattern name `n`
    shows(
        &format!("include {lib};\nn: 5;\na: (keep: {{ xs: [1, 5, 7] }}).out;"),
        "a",
        "[1, 5, 7]",
    );
    // the program's `limit` hides the file's here only: the file keeps its own
    let src = format!("include {lib};\nlimit: 20;\n");
    shows(&format!("{src}b: (ok: {{ v: 15 }}).fine;"), "b", "false");
    shows(&format!("{src}c: limit;"), "c", "20");
    // without its own, the program sees the file's
    shows(&format!("include {lib};\nc: limit;"), "c", "10");
}

#[test]
fn an_included_file_does_not_see_the_including_file() {
    let d = dir("no_includer");
    let lib = write(&d, "lib.graph", "uses: { v: wanted + 1 };\n");
    does_not_build(&format!("include {lib};\nwanted: 1;\nx: uses.v;"));
    let geo = write(&d, "geo.graph", "area: side * side;\nside: 3;\n");
    // `as`: one struct, which does not see the including file's names either
    shows(&format!("include {geo} as g;\nv: g.area;"), "v", "9");
    let leaky = write(&d, "leaky.graph", "area: outside * 2;\n");
    does_not_build(&format!("include {leaky} as g;\noutside: 4;\nv: g.area;"));
}

#[test]
fn a_file_sees_the_files_it_includes() {
    let d = dir("nested");
    let inner = write(&d, "inner.graph", "base: 7;\n");
    let outer = write(
        &d,
        "outer.graph",
        &format!("include {inner};\nnext: base + 1;\n"),
    );
    shows(&format!("include {outer};\nv: next;"), "v", "8");
    // included twice, one file is one scope
    shows(
        &format!("include {outer};\ninclude {inner};\nv: base + next;"),
        "v",
        "15",
    );
}

// ---------------------------------------------------------------- the library

#[test]
fn library_has_no_helper_fields() {
    let lib = graph_compiler::book::library::LIBRARY_SOURCE;
    // the prelude's part: the event system's `old` and `new` are what a watch saw and sees
    let lib = &lib[..lib.find("events (events.graph)").unwrap_or(lib.len())];
    for helper in [
        "sep: by",
        "tail:",
        "whole: cs",
        "cut:",
        "on: at",
        "begin:",
        "original:",
        "old: this",
        "new: with",
        "left: a",
        "right: b",
        "item: x",
        "after: match",
    ] {
        assert!(!lib.contains(helper), "the library still has `{helper}`");
    }
    // what you give and what you read are all of a library struct's fields: a helper field
    // is not there to read
    does_not_build("v: (join: { parts: [\"a\", \"b\"], by: \",\" }).sep;");
    does_not_build("v: (replace: { text: \"a-b\", this: \"-\", with: \"+\" }).original;");
    does_not_build("v: (same: { a: 1, b: 1 }).left;");
    // and they still work
    shows(
        "v: (join: { parts: [\"a\", \"b\", \"c\"], by: \", \" }).text;",
        "v",
        "\"a, b, c\"",
    );
    shows(
        "v: (split: { text: \"a,b,,c\", by: \",\" }).parts;",
        "v",
        "[\"a\", \"b\", \"\", \"c\"]",
    );
    shows(
        "v: (replace: { text: \"a-b-c\", this: \"-\", with: \"+\" }).text_after;",
        "v",
        "\"a+b+c\"",
    );
    shows(
        "v: (same: { a: [1, { x: 2 }], b: [1, { x: 2 }] }).value;",
        "v",
        "true",
    );
    shows("v: [3, 1, 2].sorted;", "v", "[1, 2, 3]");
}
