//! What a program that does not build is told, for one program of each kind of mistake: the
//! whole of what `cargo graph lint` prints for it, kept in `error_corpus.txt` beside this file
//! so that a change to any message is seen there, in review, as a change to the text.
//!
//! `UPDATE_ERRORS=1 cargo test -p cargo-graph --test error_corpus` writes the file anew.

use std::path::Path;
use std::process::Command;

/// Each mistake: a name for it, and a program that makes it.
const CORPUS: &[(&str, &str)] = &[
    // ---------------------------------------------------------------- reading the text
    ("equals sign", "a = 3;\n"),
    ("if then else", "n: 3;\nx: if n > 2 then 1 else 2;\n"),
    ("single quotes", "a: 'hello';\n"),
    ("bracket never closed", "a: [1, 2;\n"),
    ("bracket closed by the wrong one", "a: (1 + 2];\n"),
    ("text never closed", "a: \"abc;\n"),
    ("semicolon in braces", "p: { x: 1; y: 2 };\n"),
    ("and written &&", "a: true && false;\n"),
    ("default written ??", "xs: [1, 2];\nfirst: xs[0] ?? 0;\n"),
    ("word the language keeps", "x: for + 1;\n"),
    ("id with no key inside a for", "Row: { id: Id, n: Int32 };\nrows: [Row: { id, n } for n in 0..3];\n"),
    ("bad escape", "a: \"\\q\";\n"),
    // ---------------------------------------------------------------- names
    ("misspelt name", "total: 3;\nb: totl + 1;\n"),
    ("unknown name", "height: 3;\narea: width * height;\n"),
    ("misspelt set", "a: Int23;\n"),
    ("another language's word", "a: null;\n"),
    ("this", "p: { w: 3, a: this.w };\n"),
    // ---------------------------------------------------------------- fields
    ("wrong field of a struct", "point: { x: Int32, y: Int32 };\ndepth: point.z;\n"),
    ("misspelt field", "p: { width: 3, area: widht * 2 };\n"),
    ("field of a number", "n: 3;\na: n.colour;\n"),
    ("another language's field", "xs: [1, 2];\na: xs.length;\n"),
    ("index from the end of a list with no end", "n: [k for k in 0..];\nv: n[-1];\n"),
    ("index of a text", "s: \"abc\";\na: s[0];\n"),
    ("field of None", "user: { address: None };\ncity: user.address.city;\n"),
    ("field of a value that may be None", "User: { address: { city: Str } | None, city: address.city };\n"),
    ("field of a member that may be missing", "xs: [{ n: 1 }];\nv: xs[2].n;\n"),
    ("field of a member of a list given later", "s: { words: [Str; _], k: Nat, n: words[k].len };\n"),
    ("field of the first of a rest given later", "s: { xs: [Str; _], n: xs.rest.first.len };\n"),
    ("operator on the first of a list given later", "s: { xs: [Int32; _], n: xs.first + 1 };\n"),
    ("min of a list given later that may be empty", "s: { xs: [Int32; _], m: xs.min };\n"),
    ("sorted of floats given later", "s: { xs: [F64; _], o: xs.sorted };\n"),
    ("member of a list given later read again at its rest", "S: { xs: [Int32; _], c: xs.count[3] };\nS.build.visible: true;\n"),
    ("row given a member that may be None", "Item: { words: Str };\ns: { said: [Str; _], order: [Nat; _], rows: [Item: { words: said[k] } for k in order], n: rows.len };\n"),
    ("texts added with + in a handler's arm", "P: { id };\nh: EventHandler: { id, event: Init | P, s: match event { Init => \"\", _ => \"a\" + \"b\" } };\n"),
    // ---------------------------------------------------------------- entries (OPEN_QUESTIONS 159)
    ("brackets on a struct with no entries", "point: { x: 3, y: 4 };\na: point[\"x\"];\n"),
    ("walking a struct with no entries", "point: { x: 3, y: 4 };\nnames: [k for [k, _] in point];\n"),
    ("a text key on a list", "xs: [5, 6, 7];\nn: xs[\"len\"];\n"),
    ("walking a rule over a set", "double[n: Int]: n * 2;\nks: [k for [k, _] in double];\n"),
    ("fields said as no entries", "p: { x: 1, fields: 3 };\n"),
    // ---------------------------------------------------------------- empty values
    ("two statements disagree", "x: 3;\nx: 4;\n"),
    ("value outside a sized set", "a: Int8;\na: 300;\n"),
    ("narrowing with nothing in common", "a: Int8: > 200;\n"),
    ("three statements", "a: Int32;\na: > 0;\na: -3;\n"),
    ("text where a number goes", "Room: { w: Int32, h: Int32, area: w * h };\nk: Room: { w: \"wide\", h: 4 };\n"),
    ("text where a number goes, in pieces", "Room: { w: Int32, h: Int32, area: w * h };\nk: Room;\nk: { w: \"wide\", h: 4 };\n"),
    // ---------------------------------------------------------------- the direction of `:`
    ("field widened on the right of :", "Room: { w: Int32, h: Int32, area: w * h };\nlab: Room: { w: Int, h: 3 };\n"),
    ("value contradicted on the right of :", "Room: { w: Int32, h: Int32, area: w * h };\nwide: Room: { w: 10 };\nhall: wide: { w: 3 };\n"),
    ("definition written on the right of :", "Room: { w: Int32, h: Int32, area: w * h };\nx: { w: 3, h: 4 }: Room;\n"),
    ("mentioning a field of the left with _", "Shape: { kind: \"a\" | \"b\", area: Int32 };\nSq: Shape: { kind: _, side: Int32, area: side * side };\n"),
    ("usual value refused by the set", "Size: \"sm\" | \"md\" | \"lg\";\nButton: { size: Size, label: Str };\nbutton_defaults: { size: \"md\" };\nhuge: Button: { ..button_defaults, size: \"huge\", label: \"Go\" };\n"),
    ("field of the left read in another piece", "Base: { n: Int32, twice: n * 2 };\nC: Base: { a: 1 };\nC: { next: twice + 1 };\n"),
    ("added field nothing reads (warning)", "Room: { w: Int32, h: Int32, area: w * h };\nk: Room: { widht: 3, h: 4 };\nSize: { extra: Int32, total: k.h + extra }; Size.build.visible: true;\n"),
    ("closed struct given another field", "Point: Closed[{ x: Int32, y: Int32 }];\np: Point: { x: 1, yy: 2 };\n"),
    ("checked type false", "Span: Checked: { lo: Int32, hi: Int32, valid_if: lo <= hi };\nt: Span: { lo: 9, hi: 2 };\n"),
    ("checked type false, number", "Positive: Checked: { value: Int32, valid_if: value > 0 };\nmy_number: Positive: { value: -1 };\n"),
    ("struct condition false", "S: { lo: Int32, hi: Int32, lo <= hi: true };\ns: S: { lo: 9, hi: 2 };\n"),
    ("top-level condition false", "limit: 10;\nused: 12;\nused <= limit: true;\n"),
    ("condition on a path leaves nothing", "Rect: { w: Int32, h: Int32, area: w * h };\nr: Rect: { w: 3, h: 4 };\nr.area: 13;\n"),
    ("condition that cannot be seen to hold", "b: Int32;\nb + 1: 10;\n"),
    ("a rule refuses a field", "Deep: { fields[k: Str]: (Int: > 5) | Deep };\nsmall: Deep: { a: 3 };\n"),
    ("division by zero", "a: 5 / 0;\n"),
    ("result outside Int32", "a: Int32: 2000000000;\nb: Int32: a + a;\n"),
    ("pattern that does not fit", "limit: 10;\n[limit, x]: [11, 2];\n"),
    // ---------------------------------------------------------------- operators
    ("adding a text to a number", "v: 1 + \"a\";\n"),
    ("adding two texts", "a: \"x\" + \"y\";\n"),
    ("comparing a number with a text", "a: 3 == \"x\";\n"),
    ("ordering a text and a number", "a: \"x\" < 3;\n"),
    ("operator on structs", "p: { x: 1 };\na: p == p;\n"),
    // ---------------------------------------------------------------- match
    ("match with no arm for a value", "f: { x: Int32, value: match x { 0 => 1, 1 => 2 } };\n"),
    ("match arm never reached", "s: { n: Int32, v: match n { 0 => 1, _ => 2, _ => 3 } };\n"),
    ("match arm covered by the arm above (warning)", "s: { n: Int32, w: match n { > 0 => 1, > 3 => 2, _ => 0 } };\n"),
    ("match on a known value, no arm", "v: match 5 { 0 => 1, 1 => 2 };\n"),
    ("event match with a misspelt kind", "Click: { id };\nReset: { id };\nClicks: EventHandler: { count: match event { Init => 0, Click => state.count + 1, Rest => 0 } };\nclicks: Clicks: { id };\n"),
    ("event match on a name that is no kind", "limit: 3;\nClick: { id };\nClicks: EventHandler: { count: match event { Init => 0, Click => state.count + 1, limit => 0 } };\nclicks: Clicks: { id };\n"),
    ("what a value takes said as the set of its events (the old form)", "OnClick: { id };\nCounter: EventHandler: { events: [OnClick; _], count: events.len };\ncounter: Counter: { id };\n"),
    ("event narrowed without Init", "OnClick: { id };\nCounter: EventHandler: { event: OnClick, count: events.len };\ncounter: Counter: { id };\n"),
    ("event match arm outside the set event is narrowed to", "OnClick: { id };\nReset: { id };\nCounter: EventHandler: { event: Init | OnClick, count: match event { Init => 0, Reset => 0, _ => state.count + 1 } };\ncounter: Counter: { id };\n"),
    // ---------------------------------------------------------------- lists
    ("pattern that fits in several ways", "[..a, ..b]: [1, 2, 3];\n"),
    ("length of an endless list", "naturals: 0..;\nn: naturals.len;\n"),
    ("filter of an endless list", "naturals: 0..;\nsmall: [n for n: < 5 in naturals];\n"),
    ("list that needs itself", "xs: [..xs];\n"),
    ("range where any rest was meant (warning)", "low: 3;\nx: match [5, 9] { [low..] => 1, _ => 0 };\n"),
    ("range where any rest was meant, its start not defined", "x: match [5, 9] { [e..] => e, _ => 0 };\n"),
    ("warning silenced by a comment", "low: 3;\nx: match [5] { [low..] => 1, _ => 0 };  // silence: W-RANGE-MEMBER\n"),
    ("silence comment that silences nothing (warning)", "a: 1;  // silence: W-RANGE-MEMBR\n"),
    ("for over a number", "a: [x for x in 3];\n"),
    ("struct walked as a list", "point: { x: 3, y: 4 };\nv: [p for p in point];\n"),
    ("for in braces written as a pair", "zeros: { [k, 0] for k in in [\"a\", \"b\"] };\n"),
    // (the forms question 145 replaced, each refused with the new one in its help)
    ("walk in braces", "point: { x: 3, y: 4 };\ntwice: { k: v * 2 for [k, v] in point };\n"),
    ("walks joined by a comma", "grid: [[x, y] for x in 0..3, y in 0..2];\n"),
    ("struct walked as k: v", "point: { x: 3, y: 4 };\nnames: [k for k: _ in point];\n"),
    ("walk in a key read as a value", "m[k for k in [\"a\", \"b\"]]: 1;\nv: m[k for k in [\"a\", \"b\"]];\n"),
    ("misspelt id in a pattern", "Missing: id;\nfound: Int32 | Missing;\nx: { f: found, v: match f { Missign => 0, n: Int32 => n } };\n"),
    ("arm never taken", "s: { n: Int32, v: match n { Int32 => 1, other => 2 } };\n"),
    ("pattern that can never match", "number: { text: Str };\nx: match 3 { number: Number => number, _ => 0 };\n"),
    ("for pattern that can never match", "mode: \"fast\";\nxs: [0 for mode: Int in [1, 2]];\n"),
    ("pattern that reads a value of the file", "xs: [name for name in [1, 2]];\nname: xs.len;\n"),
    ("narrowing written with &", "Room: { w: Int32, h: Int32 };\nk: Room & { w: 3, h: 4 };\n"),
    ("statement written with ->", "xs: [1, 2];\nxs.len + 1 -> n;\n"),
    ("condition after a for", "xs: [1, 2, 3];\nevens: [x for x in xs, x % 2: 0];\n"),
    // ---------------------------------------------------------------- rules and structs
    ("rule written wrongly", "R[k for k: != \"a\" in Str]: Int;\n"),
    ("value that needs itself", "x: { n: n - 1 };\n"),
    // ---------------------------------------------------------------- the HTML library
    (
        "an attribute outside the set HTML gives it",
        "include \"html.graph\";\nbox: Input: { type: \"checkbox\", checked: \"yes\" };\n",
    ),
    // ---------------------------------------------------------------- Rust
    ("visible to Rust: an input with no size", "s: {\n  x: Int, y: x + 1 };\ns.build.visible: true;\n"),
    ("visible to Rust: a name not defined", "nothing.build.visible: true;\n"),
    ("`export` written", "x: 1;\nexport x;\n"),
    ("visible to Rust: a set of many values", "Big: Int: > 0;\nBig.build.visible: true;\n"),
    ("bad regex", "a: \"x\" is r\"(\";\n"),
    ("suffix no maker has", "a: 1;\nb: 5km;\n"),
    ("number with an exponent", "a: 1e5;\n"),
    ("error inside a literal maker", "half: { ..Literal, suffix: \"h\", value: number / 0 };\nx: 3h;\n"),
];

fn lint(file: &Path) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_cargo-graph"))
        .arg("lint")
        .arg(file)
        .output()
        .expect("cargo-graph runs");
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

#[test]
fn every_mistake_is_told_as_the_corpus_says() {
    let dir = std::env::temp_dir().join(format!("graph-error-corpus-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut all = String::new();
    for (name, src) in CORPUS {
        let file = dir.join("program.graph");
        std::fs::write(&file, src).unwrap();
        // (`include "html.graph";` is the HTML library, copied beside the program)
        if src.contains("include \"html.graph\";") {
            std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("../graph-html/html.graph"), dir.join("html.graph")).unwrap();
        }
        let out = lint(&file).replace(&dir.display().to_string(), "");
        let out = out.replace("/program.graph", "program.graph");
        all.push_str(&format!("## {name}\n\n{src}\n{}\n", out.trim_end()));
        all.push_str("\n\n");
    }
    let _ = std::fs::remove_dir_all(&dir);
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/error_corpus.txt");
    if std::env::var_os("UPDATE_ERRORS").is_some() {
        std::fs::write(&golden, &all).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&golden).unwrap_or_default();
    if want != all {
        let first = want
            .lines()
            .zip(all.lines())
            .position(|(a, b)| a != b)
            .unwrap_or(0);
        panic!(
            "the messages differ from tests/error_corpus.txt from line {}: \n{}\n(UPDATE_ERRORS=1 writes the file anew)",
            first + 1,
            all.lines().skip(first.saturating_sub(3)).take(20).collect::<Vec<_>>().join("\n")
        );
    }
}

/// `// silence:` in a `graph!` of a Rust file, which `cargo graph lint` reads as text: the same
/// as in a program's text. A `// silence:` comment of the Rust around it is not the program's.
#[test]
fn a_silence_comment_inside_graph_in_a_rust_file() {
    let dir = std::env::temp_dir().join(format!("graph-silence-rs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("lib.rs");
    let rs = "// silence: W-UNUSED\nmod m {\n    graph::graph! {\n        low: 3;\n        x: match [5] { [low..] => 1, _ => 0 };  // silence: W-RANGE-MEMBER\n        y: match [5] { [low..] => 1, _ => 0 };\n    }\n}\n";
    std::fs::write(&file, rs).unwrap();
    let out = lint(&file);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(out.matches("warning[").count(), 1, "{out}");
    assert!(out.contains("warning[W-RANGE-MEMBER]") && out.contains(":6:"), "{out}");
}
