//! The REPL of book section 13, replayed without a terminal.

use cargo_graph::repl::Repl;

#[test]
fn the_books_session() {
    let units = include_str!("../../graph/examples/units_book/units.graph");
    let mut r = Repl::with_source(units).expect("the units file loads");
    let session = [
        ("Adult: Int & >= 18;", ""),
        ("Adult", "Int & >= 18"),
        ("age: Adult;", ""),
        ("age + 1", "age + 1, where age: Int & >= 18"),
        ("age: 30;", ""),
        ("age + 1", "31"),
        ("trip:  Kilometres & { amount: 12.5 };", ""),
        ("time:  Hours & { amount: 1 / 4 };", ""),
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
        r.line("extern hypot: fn (Float64, Float64) => Float64 = crate::hypot;"),
        ""
    );
    assert_eq!(
        r.line("(hypot & { of: [3.float, 4.float] }).value"),
        "(hypot & { of: [3.float, 4.float] }).value, where hypot: a Rust function (crate::hypot), waiting for its Rust"
    );
    // a value of a set whose store is your own Rust type waits for that Rust too
    assert_eq!(r.line("Reading: { x: Int32, y: Int32 };"), "");
    assert_eq!(r.line("extern Reading = crate::Reading;"), "");
    assert_eq!(r.line("level: Reading & { x: 0, y: 7 };"), "");
    assert_eq!(r.line("level.y"), "7");
    assert_eq!(
        r.line("Reading & { x: 1, y: 2 }"),
        "Reading & { x: 1, y: 2 }, where Reading: kept by a Rust type (crate::Reading), waiting for its Rust"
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
    assert_eq!(r.line("lo: Int32 & > 3;"), "");
    assert_eq!(r.line("lo & < 4"), "never");
    // its value is needed here, so this is an error
    assert!(
        r.line("(lo & < 4) + 1").starts_with("error E-NEVER"),
        "{}",
        r.line("(lo & < 4) + 1")
    );
}

#[test]
fn a_struct_with_an_empty_field_is_never() {
    let mut r = Repl::new();
    assert_eq!(r.line("s: { a: Int8 & > 100 & < 50, b: 1 };"), "");
    assert_eq!(r.line("s"), "never");
}

#[test]
fn rust_shows_what_graph_writes() {
    let mut r = Repl::new();
    assert_eq!(r.line("scale: { a: Float64, double: a * 2.0 };"), "");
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
    let code = cargo_graph::repl::rust_of("include \"/etc/passwd\";");
    assert!(code.contains("include is not allowed here"), "{code}");
    // with files named on the command line, `include` reads (relative to where it runs)
    let dir = std::env::temp_dir().join(format!("graph-repl-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.graph"), "a: 41;").unwrap();
    let src = format!("include {:?};", dir.join("a.graph").display().to_string());
    let mut r = Repl::with_source_in(&src, cargo_graph::repl::Files::Read).expect("loads");
    assert_eq!(r.line("a + 1"), "42");
    let _ = std::fs::remove_dir_all(&dir);
}
