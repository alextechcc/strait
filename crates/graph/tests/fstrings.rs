//! `f"…"` and `t"…"` (book sections 2 and 10): texts with holes, short for `format`. Each
//! `f"…"` gives exactly what the long form it is short for gives: known values, values that
//! arrive from Rust, and what is left for run time.

#[path = "../../graph-compiler/tests/sections/support.rs"]
mod book_support;
use book_support::*;

/// Asserts that `short` and `long` give the same value in `src` (and that it is `expected`).
fn same(src: &str, short: &str, long: &str, expected: &str) {
    let a = value(&format!("{src}r: {short};"), "r");
    let b = value(&format!("{src}r: {long};"), "r");
    assert_eq!(a, b, "{short} against {long}");
    assert_eq!(a, expected, "{short}");
}

const VALUES: &str = "a: 2; b: \"three\"; w: 7; p: 2; xs: [1, 2]; c: { kind: \"div\" };\n";

#[test]
fn an_f_text_is_its_format() {
    same(
        VALUES,
        "f\"{a} of {b:?}\"",
        "(format & { text: \"{} of {:?}\", with: [a, b] }).value",
        "\"2 of \\\"three\\\"\"",
    );
    same(
        VALUES,
        "f\"<{c.kind}>{{x}}</{c.kind}>\"",
        "(format & { text: \"<{}>{{x}}</{}>\", with: [c.kind, c.kind] }).value",
        "\"<div>{x}</div>\"",
    );
    same(
        VALUES,
        "f\"{a * 10 + 1} {xs.len} {xs:?} {(join & { parts: [b, b], by: \\\"-\\\" }).text}\"",
        "(format & { text: \"{} {} {:?} {}\", with: [a * 10 + 1, xs.len, xs, (join & { parts: [b, b], by: \"-\" }).text] }).value",
        "\"21 2 [1, 2] three-three\"",
    );
    // escapes are those of any text
    same(
        VALUES,
        "f\"\\t{a}\\n\"",
        "(format & { text: \"\\t{}\\n\", with: [a] }).value",
        "\"\\t2\\n\"",
    );
}

#[test]
fn a_t_text_is_the_struct_format_is_given() {
    same(
        VALUES,
        "(format & t\"{a}-{b}\").value",
        "f\"{a}-{b}\"",
        "\"2-three\"",
    );
    shows(
        &format!("{VALUES}r: t\"{{a}}-{{b:>6}}\".text;"),
        "r",
        "\"{}-{:>6}\"",
    );
    shows(
        &format!("{VALUES}r: t\"{{a}}-{{b:>6}}\".with;"),
        "r",
        "[2, \"three\"]",
    );
    // the library's `Template` keeps the text and the values apart
    shows(
        &format!("{VALUES}r: (Template & t\"<p>{{b}}</p>\").value;"),
        "r",
        "\"<p>three</p>\"",
    );
}

#[test]
fn widths_and_precisions_named_with_dollar() {
    same(
        VALUES,
        "f\"[{a:>w$}] [{1.5:<w$.p$}] [{b:^w$}]\"",
        "(format & { text: \"[{:>3$}] [{:<3$.4$}] [{:^3$}]\", with: [a, 1.5, b, w, p] }).value",
        "\"[      2] [1.50   ] [ three ]\"",
    );
}

#[test]
fn rusts_whole_spec() {
    let f = |e: &str| value(&format!("{VALUES}r: {e};"), "r");
    assert_eq!(f("f\"{a:+05}\""), "\"+0002\"");
    assert_eq!(f("f\"{-5:+04}\""), "\"-005\"");
    assert_eq!(f("f\"{a:<05}\""), "\"00002\"");
    assert_eq!(
        f("f\"{a * 255 / 2:#x} {a * 255 / 2:X} {a + 3:#010b} {a * 4:o}\""),
        "\"0xff FF 0b00000101 10\""
    );
    assert_eq!(
        f("f\"{a * 617:e} {a * 625:.1e} {0.5.float:E}\""),
        "\"1.234e3 1.2e3 5E-1\""
    );
    assert_eq!(
        f("f\"{b:*^9.3}|{true:>6}|{0.5.float:+.2}\""),
        "\"***thr***|  true|+0.50\""
    );
    assert_eq!(
        f("f\"{a:5?}|{b:7?}|{xs:#?}\""),
        "\"    2|\\\"three\\\"|[1, 2]\""
    );
    // the same through `format` itself, with positions
    assert_eq!(
        f("(format & { text: \"{:.*} {2:>0$}\", with: [2, 1.5, 7] }).value"),
        "\"1.50  7\""
    );
}

#[test]
fn texts_and_withs_in_a_hole_are_those_around_it() {
    // a hole's `text` is the one where the text is written, not the field of the struct
    // `f"…"` is short for
    // A pattern in a hole is the exception (OPEN_QUESTIONS 75, open): `f"…"` is short for
    // `format & { text: …, with: [ … ] }`, and a name of a pattern is read when something in
    // scope has it, so `text` there reads that struct's own `text`, the template, and the
    // walk keeps nothing. An expression in a hole is moved out (`^text`); a pattern's name
    // has no such form.
    shows(
        "text: \"outer\"; with: \"w\"; both: [1, \"outer\"]; r: f\"{text}-{with}-{[text for text in both]:?}-{({ text }).text}\";",
        "r",
        "\"outer-w-[]-outer\"",
    );
}

#[test]
fn what_format_refuses() {
    for e in [
        "f\"{1.5:x}\"",
        "f\"{b:e}\"",
        "(format & { text: \"{:1$}\", with: [1, -2] }).value",
        "(format & { text: \"{:w$}\", with: [1] }).value",
    ] {
        rejected(&format!("{VALUES}r: {e};"));
    }
}

/// The Rust made of an `f"…"` with values from Rust is the Rust made of its long form.
#[test]
fn values_from_rust_make_the_same_rust() {
    for (short, long) in [
        (
            "f\"{name}: {n:>4} ({x:.2})\"",
            "(format & { text: \"{}: {:>4} ({:.2})\", with: [name, n, x] }).value",
        ),
        (
            "f\"{n:+05} {n:x} {x:e} {name:?} {n * 2:>w$}\"",
            "(format & { text: \"{:+05} {:x} {:e} {:?} {:>5$}\", with: [n, n, x, name, n * 2, w] }).value",
        ),
    ] {
        let prog = |e: &str| {
            format!("w: 6;\ns: {{ n: Int32, name: Str, x: Float64, r: {e} }};\nexport s;")
        };
        let (a, b) = (expand(&prog(short)), expand(&prog(long)));
        assert!(!a.contains("compile_error"), "{a}");
        assert_eq!(a, b, "{short}");
    }
}

// ---------------------------------------------------------------- Rust

mod label {
    // inside `graph!` Rust reads `f"` as an unknown prefix, so the `f` is written apart
    graph::graph! {
        label: { n: Int32, name: Str,
                 short: f "{name}: {n:>4}|{n:+05}|{n:x}",
                 long:  (format & { text: "{}: {:>4}|{:+05}|{:x}", with: [name, n, n, n] }).value };
        export label;
    }
}

#[test]
fn an_f_text_runs_as_its_format() {
    use label::*;
    let mut g = Label::new(LabelInputs {
        n: 42,
        name: "answer".into(),
    });
    let s = g.settle();
    assert_eq!(s.short(), "answer:   42|+0042|2a");
    assert_eq!(s.short(), s.long());
}

fn expand(src: &str) -> String {
    graph_codegen::expand(
        graph_compiler::Source::tokens(src.parse().expect("tokens")).relative_to(None),
        graph_codegen::Tooling::With,
    )
    .to_string()
}

#[test]
fn a_run_time_f_text_is_one_format() {
    let code = expand(
        "label: { n: Int32, name: Str, x: Float64, line: f\"<b>{name}</b> {n:>4} {x:.1} {n * 2}\" };\nexport label;",
    );
    assert!(!code.contains("compile_error"), "{code}");
    assert_eq!(code.matches("format !").count(), 1, "{code}");
    assert!(
        code.contains("\"<b>{}</b> {:>4} {:.1} {}\""),
        "the one format! has the text with its specs: {code}"
    );
}
