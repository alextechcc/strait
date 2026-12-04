//! The REPL of book section 13, replayed without a terminal.

use graph_repl::repl::Repl;

/// The files the REPL here may include, by their paths from the repository's root (it reads
/// none from disk): the units library of section 11 and `pace`, which includes it.
const FILES: &[(&str, &str)] = &[
    (
        "crates/graph/examples/units/units.graph",
        include_str!("../../../graph/examples/units/units.graph"),
    ),
    (
        "crates/graph/examples/units_book/pace.graph",
        include_str!("../../../graph/examples/units_book/pace.graph"),
    ),
];

/// The units case study of section 11: `pace`, which includes the units library.
fn units() -> String {
    "include \"crates/graph/examples/units_book/pace.graph\";\n".to_string()
}

/// A REPL with `src` loaded, its `include`s read from `FILES`.
fn repl(src: &str) -> Repl {
    Repl::with_source_in(src, graph_repl::repl::Files::Given(FILES)).expect("loads")
}

#[test]
fn the_books_session() {
    let units = units();
    let mut r = repl(&units);
    let session = [
        ("Adult: Int: >= 18;", ""),
        ("Adult", "Int: >= 18"),
        ("age: Adult;", ""),
        ("age + 1", "age + 1, where age: Int: >= 18"),
        ("age: 30;", ""),
        ("age + 1", "31"),
        ("trip:  Kilometres: { amount: 12.5 };", ""),
        ("time:  Hours: { amount: 1 / 4 };", ""),
        ("(trip / time).amount", "50"),
        ("(trip / time).unit.short_name", "\"km/h\""),
    ];
    for (input, want) in session {
        assert_eq!(r.line(input), want, "after `{input}`");
    }
}

#[test]
fn taking_statements_back() {
    let mut r = Repl::new();
    assert_eq!(r.line("a: Int32;"), "");
    assert_eq!(r.line("a: 3;"), "");
    assert_eq!(r.line("a * 2"), "6");
    assert_eq!(r.line(":undo"), "took back `a: 3;`");
    assert_eq!(r.line("a * 2"), "a * 2, where a: Int32");
    assert_eq!(r.line("a: 4;"), "");
    assert_eq!(r.line(":drop a"), "took back 2 statement(s) about `a`");
    assert!(r.line("a").starts_with("error E-NAME"), "{}", r.line("a"));
}

#[test]
fn a_statement_that_breaks_the_program_is_not_added() {
    let mut r = Repl::new();
    assert_eq!(r.line("b: 1;"), "");
    assert!(r.line("c: b.colour;").starts_with("error"));
    assert_eq!(r.line("b + 1"), "2");
}

#[test]
fn rust_is_the_edge() {
    let mut r = Repl::new();
    assert_eq!(
        r.line("extern hypot: fn (F64, F64) => F64 = crate::hypot;"),
        ""
    );
    assert_eq!(
        r.line("(hypot: { inputs: [3f64, 4f64] }).value"),
        "(hypot: { inputs: [3f64, 4f64] }).value, where hypot: a Rust function (crate::hypot), waiting for its Rust"
    );
    // a value of a set whose store is your own Rust type waits for that Rust too
    assert_eq!(r.line("Reading: { x: Int32, y: Int32 };"), "");
    assert_eq!(r.line("Reading.build.rust: \"crate::Reading\"; Reading.build.visible: true;"), "");
    assert_eq!(r.line("level: Reading: { x: 0, y: 7 };"), "");
    assert_eq!(r.line("level.y"), "7");
    assert_eq!(
        r.line("(Reading: { x: 1, y: 2 })"),
        "(Reading: { x: 1, y: 2 }), where Reading: kept by a Rust type (crate::Reading), waiting for its Rust"
    );
}

#[test]
fn a_struct_with_fields_to_give_shows_what_is_left() {
    let mut r = Repl::new();
    assert_eq!(r.line("room: { w: Int32, h: Int32, area: w * h };"), "");
    let left = r.line("room");
    assert!(left.contains("area: w * h"), "{left}");
    assert!(left.contains("w: Int32"), "{left}");
}

#[test]
fn an_empty_set_is_shown_as_never() {
    let mut r = Repl::new();
    assert_eq!(r.line("lo: Int32: > 3;"), "");
    // a question that narrows is in parentheses: `lo: < 4` alone is a statement about `lo`
    assert_eq!(r.line("(lo: < 4)"), "never");
    // its value is needed here, so this is an error
    assert!(
        r.line("(lo: < 4) + 1").starts_with("error E-NEVER"),
        "{}",
        r.line("(lo: < 4) + 1")
    );
}

#[test]
fn a_struct_with_an_empty_field_is_never() {
    let mut r = Repl::new();
    // a field holds a value, so the statement does not build (section 3), and the struct
    // asked for is shown as what it is
    assert!(r
        .line("s: { a: Int8: > 100: < 50, b: 1 };")
        .starts_with("error E-NEVER"));
    assert_eq!(r.line("{ a: Int8: > 100: < 50, b: 1 }"), "never");
}

#[test]
fn rust_shows_what_graph_writes() {
    let mut r = Repl::new();
    assert_eq!(r.line("scale: { a: F64, double: a * 2.0 };"), "");
    // Rust sees only the names made visible (section 12)
    assert!(r.line(":rust").contains("Rust sees nothing of this program"));
    assert_eq!(r.line("scale.build.visible: true;"), "");
    let code = r.line(":rust");
    assert!(code.contains("pub struct ScaleInputs"), "{code}");
    assert!(code.contains("pub a: f64"), "{code}");
}

#[test]
fn lines_typed_read_no_files() {
    let mut r = Repl::new();
    for l in ["include \"/etc/passwd\";", "include \"Cargo.toml\" as c;"] {
        let out = r.line(l);
        assert!(out.contains("include is not allowed here"), "{out}");
    }
    let code = graph_repl::repl::rust_of("include \"/etc/passwd\";");
    assert!(code.contains("include is not allowed here"), "{code}");
    // with files named on the command line, `include` reads (relative to where it runs)
    let dir = std::env::temp_dir().join(format!("graph-repl-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.graph"), "a: 41;").unwrap();
    let src = format!("include {:?};", dir.join("a.graph").display().to_string());
    let mut r = Repl::with_source_in(&src, graph_repl::repl::Files::Read).expect("loads");
    assert_eq!(r.line("a + 1"), "42");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn defs_lists_the_names_defined() {
    let mut r = Repl::new();
    assert_eq!(r.line(":defs"), "nothing is defined yet");
    for l in [
        "Adult: Int: >= 18;",
        "age: Adult;",
        "scale: { a: F64, double: a * 2.0 };",
        "n: 3;",
        "age: 30;",
        "Red: id;",
    ] {
        assert_eq!(r.line(l), "", "{l}");
    }
    // in source order, each name once, with what the REPL answers for it, and the structs
    // Rust runs marked
    assert_eq!(
        r.line(":defs"),
        "typed:\n  Adult: Int: >= 18\n  age: 30\n  scale: { a: F64, double: a * 2f64 }   (Rust runs it)\n  n: 3\n  Red: an id"
    );
    // by prefix
    assert_eq!(r.line(":defs a"), "typed:\n  age: 30");
    assert_eq!(r.line(":defs zz"), "no name starts with `zz`");
    let d = r.defs("s");
    assert_eq!(d.len(), 1);
    assert!(d[0].runs && d[0].group == "typed");
}

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    use super::*;

    #[test]
    #[ignore = "slow: the full tier"]
    fn defs_groups_the_names_of_files_loaded() {
        let files = vec![
            ("units.graph".to_string(), FILES[0].1.to_string()),
            (
                "mine.graph".to_string(),
                "mine: metre;\ndouble: { x: F64, y: x * 2.0 };\n".to_string(),
            ),
        ];
        let mut r = Repl::with_files_in(&files, graph_repl::repl::Files::Refused).expect("loads");
        assert_eq!(r.line("trip: Kilometres: { amount: 12.5 };"), "");
        let d = r.defs("");
        assert_eq!(d[0].name, "trip");
        assert_eq!(d[0].group, "typed");
        let groups: Vec<&str> = d.iter().map(|x| x.group.as_str()).collect();
        let first_mine = groups.iter().position(|g| *g == "mine.graph").unwrap();
        assert!(groups[1..first_mine].iter().all(|g| *g == "units.graph"));
        assert!(d
            .iter()
            .any(|x| x.name == "Kilometres" && x.group == "units.graph"));
        assert!(d.iter().any(|x| x.name == "double" && x.runs), "{d:?}");
        // every answer is one line
        assert!(d.iter().all(|x| !x.answer.contains('\n')));
        let text = r.line(":defs");
        assert!(text.starts_with("typed:\n  trip: "), "{text}");
        assert!(text.contains("\nunits.graph:\n  Dims: "), "{text}");
        assert!(text.contains("\nmine.graph:\n  mine: "), "{text}");
    }
}

#[test]
fn defs_library_lists_the_library() {
    let mut r = Repl::new();
    let text = r.line(":defs library");
    for want in [
        "lists:\n  List: ",
        "structs:\n",
        "  split: { text, by, parts }: ",
        "  format: { text: Str, with: List, value: Str }",
        "  Map: { keys, values, len }: ",
        "  same: ",
        "  join: ",
        "ids:\n  None: ",
        "  Missing: ",
        "fields of a number:\n  abs: ",
        "fields of a text:\n",
        "fields of a list:\n",
    ] {
        assert!(text.contains(want), "{want:?} in\n{text}");
    }
    // nothing is listed for a struct: its fields are walked through `s.fields`
    assert!(!text.contains("\nfields of a struct:"), "{text}");
    assert!(text.lines().all(|l| l.chars().count() < 200));
    // a prefix after `library`
    let d = r.defs("library sp");
    let names: Vec<&str> = d.iter().map(|x| x.name.as_str()).collect();
    assert_eq!(names, ["spans", "spans_apart", "split", "split_from"]);
}

#[test]
fn help_lists_the_commands() {
    let mut r = Repl::new();
    let h = r.line(":help");
    for c in [
        ":undo", ":drop", ":left", ":steps", ":rust", ":defs", ":help",
    ] {
        assert!(h.contains(c), "{c} in {h}");
    }
    assert!(r.line(":nope").contains(":help"));
}

// A struct name alone is answered with what is left of it, found without writing out its
// whole set (which took 40 to 190 ms a name for the units library's structs, 1.1 s for these
// five in a debug build).
#[test]
fn a_struct_name_is_answered_quickly() {
    let units = units();
    let mut r = repl(&units);
    let t = std::time::Instant::now();
    for n in ["Quantity", "Length", "convert", "close", "pace"] {
        let a = r.line(n);
        assert!(
            a.starts_with(&format!("{n}: {{")) || a.contains(&format!("\n{n}: {{")),
            "{a}"
        );
    }
    let took = t.elapsed();
    assert!(took.as_millis() < 700, "took {took:?}");
}

#[test]
fn completes_names() {
    let mut r = Repl::new();
    assert_eq!(r.line("apples: 3;"), "");
    assert_eq!(r.line("apricot: 4;"), "");
    let (start, cs) = r.complete("x: ap", 5);
    assert_eq!(start, 3);
    assert_eq!(cs, ["apples", "apricot"]);
    // the library's names, the language's sets and words, and commands
    assert!(r.complete("spl", 3).1.contains(&"split".to_string()));
    assert!(r.complete("Lis", 3).1.contains(&"List".to_string()));
    assert!(r.complete("Int3", 4).1.contains(&"Int32".to_string()));
    assert!(r.complete("mat", 3).1.contains(&"match".to_string()));
    assert_eq!(r.complete(":de", 3).1, [":defs"]);
}

#[test]
fn completes_the_fields_of_a_list() {
    let mut r = Repl::new();
    assert_eq!(r.line("a: [1, 2, 3]"), "");
    let (start, cs) = r.complete("a.", 2);
    assert_eq!(start, 2);
    for f in [
        "len",
        "first",
        "rest",
        "sum",
        "sorted",
        "enumerated",
        "pairs",
        "is_unique",
    ] {
        assert!(cs.contains(&f.to_string()), "{f} in {cs:?}");
    }
    // the fields that back notation (`repr`) come last; the operators are no fields of a
    // list (`==` reads the prelude's `operators.eq`, OPEN_QUESTIONS 139), so none is offered
    let repr = cs.iter().position(|c| c == "repr").unwrap();
    assert!(cs.iter().position(|c| c == "sum").unwrap() < repr);
    assert!(!cs.iter().any(|c| c == "eq" || c == "cmp"), "{cs:?}");
    assert_eq!(r.complete("a.so", 4).1, ["sorted", "sorted_by"]);
    assert_eq!(r.complete("[1, 2].en", 9).1, ["enumerated"]);
    // a struct's own fields
    assert_eq!(r.line("p: { width: 1, height: 2 }"), "");
    assert_eq!(r.complete("p.wi", 4).1, ["width"]);
}

#[test]
fn completes_the_fields_of_a_unit() {
    let units = units();
    let mut r = repl(&units);
    assert_eq!(r.line("trip: Kilometres: { amount: 12.5 };"), "");
    let line = "trip.unit.";
    let (start, cs) = r.complete(line, line.len());
    assert_eq!(start, line.len());
    for f in ["dims", "offset", "scale", "short_name"] {
        assert!(cs.contains(&f.to_string()), "{f} in {cs:?}");
    }
    assert_eq!(r.complete("trip.unit.sh", 12).1, ["short_name"]);
}

#[test]
fn completes_the_fields_still_to_give() {
    let mut r = Repl::new();
    assert_eq!(r.line("Room: { w: Int32, h: Int32, area: w * h };"), "");
    let line = "(Room: { w: 1, ";
    let (start, cs) = r.complete(line, line.len());
    assert_eq!(start, line.len());
    assert_eq!(cs, ["h"]);
    assert_eq!(r.complete("(Room: { ", 10).1, ["h", "w"]);
    assert_eq!(r.complete("k: Room: { ", 11).1, ["h", "w"]);
    // a statement's own braces are not `Room`'s
    assert!(r.complete("Room: { ", 8).1.is_empty());
    // and a definition Rust sees is a definition of the session
    assert_eq!(r.line("Box: { s: Int32, v: s * s }; Box.build.visible: true;"), "");
    assert_eq!(r.complete("(Box: { ", 8).1, ["s"]);
}

#[test]
fn a_missing_field_says_what_to_write() {
    let mut r = Repl::new();
    assert_eq!(r.line("a: [1, 2]"), "");
    assert!(r.line("a.members").contains("a list is its own members"));
    assert!(r.line("a.lenn").contains("did you mean `len`?"));
    assert_eq!(r.line("s: in [1, 2]"), "");
    assert!(r.line("s.values").contains("`members`"));
}

#[test]
fn completes_and_answers_in_the_holes_of_a_text() {
    let mut r = Repl::new();
    assert_eq!(r.line("p: { width: 1, height: 2 }"), "");
    // in a hole, as anywhere: names and fields
    for line in [
        "x: f\"{p.wi",
        "x: f\"<b>{p.wi",
        "x: f\"{(p: { height: 2 }).wi",
    ] {
        assert_eq!(r.complete(line, line.len()).1, ["width"], "{line}");
    }
    // (`po`: the library's names beginning with `po`; those beginning with `p` include the
    // parser's steps, `parse_…`)
    assert_eq!(r.complete("f\"{a} {po", 9).1, ["pos_from", "postlude", "power"]);
    assert!(r
        .complete("f\"{a} {spl", 10)
        .1
        .contains(&"split".to_string()));
    // a question written with `f"…"` is answered as its `format`
    assert_eq!(r.line("f\"{p.width}x{p.height:>3}\""), "\"1x  2\"");
    assert_eq!(
        r.line("f\"<p>{p.width}</p>\".template"),
        "\"<p>{}</p>\""
    );
}

/// A line that reads as neither a statement nor a question is told about the error that got
/// further: a statement that goes wrong after its `:` is not a question gone wrong at `:`.
#[test]
fn a_line_that_does_not_read_gets_the_error_about_what_was_meant() {
    let mut r = Repl::new();
    let e = r.line("x: if true then 1 else 2;");
    assert!(e.contains("`if`") && e.contains("`match"), "{e}");
    let e = r.line("a: { x: 1; y: 2 };");
    assert!(e.contains("separated by `,`"), "{e}");
    let e = r.line("a: true && false;");
    assert!(e.contains("`and`"), "{e}");
    let e = r.line("a = 3");
    assert!(e.contains("`name: set;`"), "{e}");
    // a question that goes wrong is still told as a question
    let e = r.line("1 + ");
    assert!(e.contains("expected a value"), "{e}");
    let e = r.line("a: [1, 2");
    assert!(e.contains("this `[` is never closed"), "{e}");
}

#[test]
fn a_set_taken_from_an_included_file_is_written_from_that_file() {
    // the text of `Vec2`'s fields is in `vectors.graph`, not in the program
    let dir = std::env::temp_dir().join(format!("graph-repl-vec-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("vectors.graph"),
        "// a line that moves the text along, so a cut from the wrong file shows\nVec2: { x: Rational, y: Rational };\nhelper: 3;\n",
    )
    .unwrap();
    let src = format!(
        "include {:?} as vectors;\n{{ Vec2 }}: vectors;",
        dir.join("vectors.graph").display().to_string()
    );
    let mut r = Repl::with_source_in(&src, graph_repl::repl::Files::Read).expect("loads");
    let out = r.line("Vec2");
    assert!(out.contains("x: Rational") && out.contains("y: Rational"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sets_of_numbers_are_written_as_a_rust_programmer_would() {
    let code = graph_repl::repl::rust_of(
        "Gap: Int: ((>= 1: <= 3) | (>= 7: <= 9));\nEven: Int: % 2 == 0;\ncheck: { d: Int32, gap: d is Gap, even: d is Even };\ncheck.build.visible: true;",
    );
    let flat: String = code.split_whitespace().collect();
    assert!(flat.contains("matches!(self.inputs.d,1..=3|7..=9)"), "{code}");
    assert!(flat.contains("self.inputs.d%2==0"), "{code}");
}

/// A line's warnings are told under it, and a `// silence:` comment at its end is kept with
/// the statement (book: When a program does not build, "Silencing a warning").
#[test]
fn a_lines_warnings_and_its_silence_comment() {
    let mut r = Repl::new();
    assert_eq!(r.line("low: 3"), "");
    let warned = r.line("x: match [5] { [low..] => 1, _ => 0 }");
    assert!(warned.starts_with("warning W-RANGE-MEMBER: `low..` here is one member"), "{warned}");
    assert_eq!(r.line("y: match [5] { [low..] => 1, _ => 0 }  // silence: W-RANGE-MEMBER"), "");
    assert!(r.typed().last().unwrap().ends_with("// silence: W-RANGE-MEMBER"));
    assert_eq!(r.line("y"), "1");
    // a question's warnings come after its answer, and a comment silences them too
    let asked = r.line("match [5] { [low..] => 1, _ => 0 }");
    assert_eq!(asked.lines().next(), Some("1"));
    assert!(asked.contains("warning W-RANGE-MEMBER"), "{asked}");
    assert_eq!(r.line("match [5] { [low..] => 1, _ => 0 }  // silence: W-RANGE-MEMBER"), "1");
    // a comment that silences nothing is told
    let unused = r.line("z: 4  // silence: W-UNUSED");
    assert!(unused.starts_with("warning W-SILENCE-UNUSED: `W-UNUSED` is not given on this line"), "{unused}");
    // a plain comment is still taken out
    assert_eq!(r.line("w: 5  // five"), "");
    assert_eq!(r.typed().last().unwrap(), "w: 5;");
}

#[test]
fn a_bare_rest_in_the_repl() {
    let mut r = Repl::new();
    assert_eq!(r.line("match [7, 8, 9] { [e, ..] => e, [] => 0 }"), "7");
    assert_eq!(r.line("[5, 0, 6] is [.., 0, ..]"), "true");
}
