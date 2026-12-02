//! `f"…"` (book sections 2 and 10, OPEN_QUESTIONS 137 to 139): a text with holes, the
//! library's `Template`, which is a `Str`. Each `f"…"` gives exactly what the long form
//! of `format` gives: known values, values that arrive from Rust, and what is left for run
//! time.

use crate::book_support as book_support;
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
        "(format: { text: \"{} of {:?}\", with: [a, b] }).value",
        "\"2 of \\\"three\\\"\"",
    );
    same(
        VALUES,
        "f\"<{c.kind}>{{x}}</{c.kind}>\"",
        "(format: { text: \"<{}>{{x}}</{}>\", with: [c.kind, c.kind] }).value",
        "\"<div>{x}</div>\"",
    );
    same(
        VALUES,
        "f\"{a * 10 + 1} {xs.len} {xs:?} {(join: { parts: [b, b], by: \\\"-\\\" }).text}\"",
        "(format: { text: \"{} {} {:?} {}\", with: [a * 10 + 1, xs.len, xs, (join: { parts: [b, b], by: \"-\" }).text] }).value",
        "\"21 2 [1, 2] three-three\"",
    );
    // escapes are those of any text
    same(
        VALUES,
        "f\"\\t{a}\\n\"",
        "(format: { text: \"\\t{}\\n\", with: [a] }).value",
        "\"\\t2\\n\"",
    );
}

#[test]
fn an_f_text_is_a_template_that_keeps_its_parts() {
    same(
        VALUES,
        "Template: { template: \"{}-{}\", values: [a, b] }",
        "f\"{a}-{b}\"",
        "\"2-three\"",
    );
    shows(
        &format!("{VALUES}r: f\"{{a}}-{{b:>6}}\".template;"),
        "r",
        "\"{}-{:>6}\"",
    );
    shows(
        &format!("{VALUES}r: f\"{{a}}-{{b:>6}}\".values;"),
        "r",
        "[2, \"three\"]",
    );
    shows(
        &format!("{VALUES}r: f\"<p>{{b}}</p>\".text;"),
        "r",
        "\"<p>three</p>\"",
    );
}

#[test]
fn a_template_is_a_str() {
    let f = |e: &str| value(&format!("{VALUES}t: f\"{{a}} of {{b}}\";\nr: {e};"), "r");
    // shown as its text
    assert_eq!(f("t"), "\"2 of three\"");
    // compared, either side
    assert_eq!(f("t == \"2 of three\""), "true");
    assert_eq!(f("\"2 of three\" == t"), "true");
    assert_eq!(f("t != \"2 of 3\""), "true");
    assert_eq!(f("t < \"3\""), "true");
    // a text's fields
    assert_eq!(f("t.len"), "10");
    assert_eq!(f("t.upper"), "\"2 OF THREE\"");
    assert_eq!(f("t.chars[0]"), "\"2\"");
    // matched against texts and sets of texts, and narrowed by them: still the template
    assert_eq!(f("(Str: t).template"), "\"{} of {}\"");
    assert_eq!(f("(r\"[0-9] of [a-z]+\": t).values.len"), "2");
    assert_eq!(f("match t { \"2 of three\" => 1, _ => 2 }"), "1");
    assert_eq!(f("match t { s: Str => s.len, _ => 0 }"), "10");
    assert_eq!(f("t is Str"), "true");
    assert_eq!(f("t is r\"[0-9] of [a-z]+\""), "true");
    // a field whose set is `Str`, a member of `[Str; _]`, `join`, a hole
    assert_eq!(f("({ s: Str, n: s.len }: { s: t }).n"), "10");
    assert_eq!(f("(join: { parts: [t, f\"{a}\"], by: \"; \" }).text"), "\"2 of three; 2\"");
    assert_eq!(f("f\"[{t}]\""), "\"[2 of three]\"");
    assert_eq!(f("f\"[{t:?}]\""), "\"[\\\"2 of three\\\"]\"");
    // its own members
    assert_eq!(f("t is { template: Str }"), "true");
    assert_eq!(f("t.values.len"), "2");
    // `Html` reads its parts, and is markup, no `Str`
    assert_eq!(f("(Html: f\"<b>{b}&{a}</b>\").html"), "\"<b>three&2</b>\"");
    assert_eq!(f("(Html: f\"<b>{\\\"<\\\"}</b>\").html"), "\"<b>&lt;</b>\"");
    assert_eq!(f("(Html: f\"<b>{b}</b>\") is Str"), "false");
}

#[test]
fn a_template_of_sets_keeps_what_is_known_of_its_text() {
    // texts ending in " points": never "", and `len` at least 7
    let src = "points: Int32;\nt: f\"{points} points\";\n";
    shows(&format!("{src}r: match t {{ \"\" => 0, _ => 1 }};"), "r", "1");
    shows(&format!("{src}r: (ends_with: {{ text: t, this: \" points\" }}).value;"), "r", "true");
    // a template made only of sets is the set of texts it writes
    shows("p: \"ab\";\nWord: r\"[a-z]+\";\nr: true is (f\"{p}{Str}\" is Word);", "r", "true");
}

#[test]
fn widths_and_precisions_named_with_dollar() {
    same(
        VALUES,
        "f\"[{a:>w$}] [{1.5:<w$.p$}] [{b:^w$}]\"",
        "(format: { text: \"[{:>3$}] [{:<3$.4$}] [{:^3$}]\", with: [a, 1.5, b, w, p] }).value",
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
        f("f\"{a * 617:e} {a * 625:.1e} {0.5f64:E}\""),
        "\"1.234e3 1.2e3 5E-1\""
    );
    assert_eq!(
        f("f\"{b:*^9.3}|{true:>6}|{0.5f64:+.2}\""),
        "\"***thr***|  true|+0.50\""
    );
    assert_eq!(
        f("f\"{a:5?}|{b:7?}|{xs:#?}\""),
        "\"    2|\\\"three\\\"|[1, 2]\""
    );
    // the same through `format` itself, with positions
    assert_eq!(
        f("(format: { text: \"{:.*} {2:>0$}\", with: [2, 1.5, 7] }).value"),
        "\"1.50  7\""
    );
}

#[test]
fn templates_and_values_in_a_hole_are_those_around_it() {
    // a hole's `template` is the one where the text is written, not the field of the struct
    // `f"…"` is short for
    // A pattern in a hole is the exception (OPEN_QUESTIONS 75, open): `f"…"` is short for
    // `Template: { template: …, values: [ … ] }`, and a name of a pattern is read when
    // something in scope has it, so `template` there reads that struct's own `template`, and
    // the walk keeps nothing. An expression in a hole is moved out (`^template`); a pattern's
    // name has no such form.
    shows(
        "template: \"outer\"; values: \"w\"; both: [1, \"outer\"]; r: f\"{template}-{values}-{[template for template in both]:?}-{({ template }).template}\";",
        "r",
        "\"outer-w-[]-outer\"",
    );
    // and so is `text`; `with` is a name like any other there
    shows("text: \"t\"; with: \"w\"; r: f\"{text}-{with}\";", "r", "\"t-w\"");
}

#[test]
fn what_format_refuses() {
    for e in [
        "f\"{1.5:x}\"",
        "f\"{b:e}\"",
        "(format: { text: \"{:1$}\", with: [1, -2] }).value",
        "(format: { text: \"{:w$}\", with: [1] }).value",
    ] {
        rejected(&format!("{VALUES}r: {e};"));
    }
}

/// The Rust made of an `f"…"` with values from Rust is the Rust made of its long form, the
/// `Template` it is short for (and `format!`, as `format`'s: `an_f_text_runs_as_its_format`).
#[test]
fn values_from_rust_make_the_same_rust() {
    for (short, long) in [
        (
            "f\"{name}: {n:>4} ({x:.2})\"",
            "Template: { template: \"{}: {:>4} ({:.2})\", values: [name, n, x] }",
        ),
        (
            "f\"{n:+05} {n:x} {x:e} {name:?} {n * 2:>w$}\"",
            "Template: { template: \"{:+05} {:x} {:e} {:?} {:>5$}\", values: [n, n, x, name, n * 2, w] }",
        ),
    ] {
        let prog = |e: &str| {
            format!("w: 6;\ns: {{ n: Int32, name: Str, x: F64, r: {e} }};\ns.build.visible: true;")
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
                 long:  (format: { text: "{}: {:>4}|{:+05}|{:x}", with: [name, n, n, n] }).value };
        label.build.visible: true;
    }
}

#[test]
fn an_f_text_runs_as_its_format() {
    use label::*;
    let g = Label::new(LabelInputs {
        n: 42,
        name: "answer".into(),
    });
    assert_eq!(g.short(), "answer:   42|+0042|2a");
    assert_eq!(g.short(), g.long());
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
        "label: { n: Int32, name: Str, x: F64, line: f\"<b>{name}</b> {n:>4} {x:.1} {n * 2}\" };\nlabel.build.visible: true;",
    );
    assert!(!code.contains("compile_error"), "{code}");
    assert_eq!(code.matches("format !").count(), 1, "{code}");
    assert!(
        code.contains("\"<b>{}</b> {:>4} {:.1} {}\""),
        "the one format! has the text with its specs: {code}"
    );
}
