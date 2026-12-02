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
    // (the statements, not the comments: a doc says what `a * b` is short for,
    // `operators.mul[{ left: a, right: b }]`)
    let lib: String = lib
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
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

// ---------------------------------------------------------------- traps (TODO, ev-review)

/// The warnings of `src`, after the values at `paths` are worked out (a warning is about
/// what is worked out).
fn warnings_after(src: &str, paths: &[&str]) -> Vec<String> {
    let p = program(src);
    for path in paths {
        let _ = p.show(path);
    }
    p.warnings().iter().map(|w| format!("{}: {}", w.code, w.text())).collect()
}

fn warnings_of(src: &str) -> Vec<String> {
    warnings_after(src, &[])
}

#[test]
fn an_error_met_in_an_included_file_is_told_at_the_programs_place() {
    let d = dir("told_here");
    let error = |src: &str| match source(src).evaluate() {
        Ok(_) => panic!("builds: {src}"),
        Err(e) => e,
    };
    // a definition of the included file that does not build: told at the `include`
    let lib = write(&d, "plus.graph", "// the sum of two values\n\n\nPlus: { a: _, b: _, value: a + b };\n");
    let e = error(&format!("// a program\n\ninclude {lib};\nx: 1;\n"));
    assert_eq!(e.line(), 3, "{e}");
    assert!(e.because.iter().any(|b| b.contains("line 4 of the included file `plus`")), "{e}");
    // an error met in the included file while working out the program's expression: told
    // at the program's line
    let lib = write(&d, "grow.graph", "// a box\n\n\nBox: { w: Int8 };\nGrow: { n: Int, value: (Box: { w: n }).w };\n");
    let e = error(&format!("include {lib};\n\n\nbig: 300;\nx: (Grow: {{ n: big }}).value;\n"));
    assert_eq!(e.line(), 5, "{e}");
}

#[test]
fn a_field_that_reads_its_own_name_warns_where_an_outer_one_is() {
    let src = "Row: { editing: Bool, n: Int };\nlist: { editing: 2, rows: [Row: { n: k, editing: editing == k } for k in [1, 2]] };";
    let w = warnings_after(src, &["list.rows[1].n"]);
    assert!(w.iter().any(|w| w.starts_with("W-READS-ITSELF") && w.contains("`editing`")), "{w:?}");
    // `^editing` is the outer one: no warning, and the value is right
    let fixed = src.replace("editing: editing ==", "editing: ^editing ==");
    let fixed = format!("{fixed}\nr: list.rows[1].editing;");
    let w = warnings_after(&fixed, &["r"]);
    assert!(!w.iter().any(|w| w.starts_with("W-READS-ITSELF")), "{w:?}");
    shows(&fixed, "r", "true");
}

#[test]
fn a_copied_field_that_hides_an_outer_name_warns() {
    // `total` beside `..before` is the copied `before.total`; outside, the struct's own
    let src = "before: { total: 5, seen: 0 };\nC: { total: Int, next: { ..before, seen: total + 1 } };\nc: (C: { total: 9 }).next.seen;";
    let w = warnings_of(src);
    assert!(w.iter().any(|w| w.starts_with("W-COPY-HIDES") && w.contains("`before.total`")), "{w:?}");
    shows(src, "c", "6");
    // written as `before.total`: no warning
    let plain = src.replace("seen: total + 1", "seen: before.total + 1");
    let w = warnings_of(&plain);
    assert!(!w.iter().any(|w| w.starts_with("W-COPY-HIDES")), "{w:?}");
    // a copied field read on the right of `Button:` is the same field as `Button`'s: no warning
    let button = "Button: { size: Str, label: Str };\nd: { size: \"md\" };\nb: Button: { ..d, label: f\"{size}\" };";
    let w = warnings_of(button);
    assert!(!w.iter().any(|w| w.starts_with("W-COPY-HIDES")), "{w:?}");
    shows(button, "b.label", "\"md\"");
}

/// A name inside braces on the right of `x:` finds `x`'s own fields first: in `(join: {
/// parts: [c for c in text.chars], by: "" })`, `text` is `join`'s own `text`, which is worked
/// out from `parts`, and `{ text }` inside braces on the right of `text:` is that field
/// itself. A field that needs itself has no value (book, "Naming the value being defined"),
/// through a library field worked out natively too: the program does not build, and the error
/// says which name needed itself, whether the struct around is given a text or its set.
#[test]
fn a_name_that_finds_the_field_being_written_has_no_value() {
    let cases = [
        // `text` is `join`'s own `text`
        ("q: { text: Str, plain: (join: { parts: [c for c in text.chars], by: \"\" }).text };\n", "`text` here needs `parts`"),
        // `{ text }` in `split`'s braces is `join`'s `text` (the next `text` out)
        ("q: { text: Str, plain: Str: (join: { parts: (split: { text, by: \"a\" }).parts, by: \"b\" }).text };\nx: (q: { text: \"cat\" }).plain;\n", "`text` here needs `parts`"),
        // `{ text }` in the inner braces is the outer braces' `text`, the field being written
        ("q: { text: Str, plain: (replace: { text: (replace: { text, this: \"a\", with: \"b\" }).text_after, this: \"c\", with: \"d\" }).text_after };\nx: (q: { text: \"cat\" }).plain;\n", "`text` here is read while it is being worked out"),
        // the same with numbers
        ("h: { a: Int32, v: a + 1 };\ng: { a: Int32, p: (h: { a: (h: { a }).v }).v };\n", "`a` here is read while it is being worked out"),
    ];
    for (src, why) in cases {
        let e = source(src).evaluate().err().unwrap_or_else(|| panic!("builds:\n{src}"));
        assert_eq!(e.code, "E-NEVER", "{e}\n{src}");
        assert!(e.because.iter().any(|b| b.contains(why)), "{e}\n{src}");
    }
    // written with the names meant: `^^text` is the `text` two out, past `join`'s
    shows(
        "q: { text: Str, plain: (join: { parts: (split: { text: ^^text, by: \"a\" }).parts, by: \"b\" }).text };\nx: (q: { text: \"cat\" }).plain;\n",
        "x",
        "\"cbt\"",
    );
    shows(
        "q: { text: Str, plain: (replace: { text: (replace: { text: ^^text, this: \"a\", with: \"b\" }).text_after, this: \"c\", with: \"d\" }).text_after };\nx: (q: { text: \"cat\" }).plain;\n",
        "x",
        "\"dbt\"",
    );
    shows(
        "q: { s: Str, plain: (join: { parts: [match c { \"'\" => \"\\\\'\", o => o } for c in s.chars], by: \"\" }).text };\nx: (q: { s: \"a'b\" }).plain;\n",
        "x",
        "\"a\\\\'b\"",
    );
}
