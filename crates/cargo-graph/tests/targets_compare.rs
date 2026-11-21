//! Each program's generated Rust against its hand-written target
//! (`crates/graph-codegen/tests/targets/`): lines of code (not blank, not comments; for a
//! target, everything before its scenarios) within a ceiling of the target's, and none of
//! the patterns that do no work.
//!
//! The ceilings are where the generator is today; each is lowered as the generator comes
//! closer to its target (the aim is about 1.2).

use std::path::Path;

fn expand(src: &str, dir: Option<&Path>) -> String {
    let (src, dir) = (src.to_string(), dir.map(Path::to_path_buf));
    let out = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            let ts: proc_macro2::TokenStream = src.parse().expect("tokens");
            graph_codegen::book_expand_with(
                ts,
                dir,
                graph_compiler::book::include::Files::Read,
                false,
            )
            .to_string()
        })
        .unwrap()
        .join()
        .unwrap();
    let ts: proc_macro2::TokenStream = out.parse().unwrap();
    prettyplease::unparse(&syn::parse2::<syn::File>(ts).expect("Rust"))
}

fn lines(code: &str) -> usize {
    code.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("//"))
        .count()
}

fn target(name: &str) -> usize {
    let path = format!(
        "{}/../graph-codegen/tests/targets/{name}.rs",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).expect(&path);
    let code = match text.find("the scenarios") {
        Some(i) => &text[..i],
        None => &text[..],
    };
    lines(code)
}

fn example(dir: &str, file: &str) -> String {
    let d = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../graph/examples")
        .join(dir);
    let src = std::fs::read_to_string(d.join(file)).unwrap();
    expand(&src, Some(&d))
}

const STEP: &str = r#"
Inc:  { kind: "inc", x: Int32, result: x + 1 };
Dbl:  { kind: "dbl", x: Int32, result: x * 2 };
Step: Inc | Dbl;
run:  { step: Step, out: step.result };
export run;
export Step;
"#;

const SCALE_ACC: &str = r#"
scale: { a: Float64, b: Float64, double: a * 2.0, triple: b * 3.0 };
acc:   { step: Int32, total: Int64, grown: total + step,
         next: { total: Int64 & match grown { t & Int64 => t, _ => 0 } },
         big: next.total > 5 };
export scale;
export acc;
"#;

const CLAMP: &str = r#"
clamp: { n: Int32, value: Int8 & n };
room:  { w: Int32, h: Int32, left: w % h };
s:     { n: Int32, n > 0: true, small: Int8 & n };
clamped: { n: Int32, value: Int8 & match n { m & Int8 => m, > 127 => 127, _ => -128 } };
export clamp; export room; export s; export clamped;
"#;

/// Patterns of code that does no work: an always-true guard, a slot read back out of an
/// `Option` it is always in, a memo of template instances with nothing recursive, hashing of
/// values, and a value cloned whole to read one field.
const FORBIDDEN: &[&str] = &[
    "if true",
    "slot evaluated",
    "TemplateMemo",
    "__id_",
    "mix(",
    "clone().0",
    "clone().1",
    // a refusal is a named constant, not a `Mismatch` made where it is returned
    "Err(Mismatch::at(",
    "Err(::graph_runtime::Mismatch::at(",
    // a range test is a range pattern
    "(i8::MIN as i32) <=",
    // a set the program names and exports has a Rust item: its alias
    "has no Rust item of its own",
];

/// What every target has and the generated code must have too (compared without spaces):
/// `Clone, Copy` on the settled view, `#[must_use]` on `to_outputs`.
const EVERYWHERE: &[&str] = &["#[derive(Clone,Copy)]pubstruct", "#[must_use]"];

/// Whether the code has this, compared without spaces (`prettyplease` spaces the tokens of a
/// macro's arguments as it likes).
fn has(code: &str, want: &str) -> bool {
    let squeeze = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    squeeze(code).contains(&squeeze(want))
}

fn check(name: &str, code: &str, ceiling: f64) {
    check_with(name, code, ceiling, &[]);
}

/// `check`, and each of `wanted` is in the code: what the target has that the generator
/// must keep writing.
fn check_with(name: &str, code: &str, ceiling: f64, wanted: &[&str]) {
    for bad in FORBIDDEN {
        assert!(!code.contains(bad), "{name}: `{bad}` in\n{code}");
    }
    for want in EVERYWHERE.iter().chain(wanted) {
        assert!(has(code, want), "{name}: no `{want}` in\n{code}");
    }
    let (got, want) = (lines(code), target(name));
    let ratio = got as f64 / want as f64;
    eprintln!("{name}: generated {got} lines, target {want}: {ratio:.2}");
    assert!(
        ratio <= ceiling,
        "{name}: {got} lines against {want} ({ratio:.2} > {ceiling})"
    );
}

#[test]
fn pace_against_its_target() {
    check_with(
        "pace",
        &example("units_book", "units.graph"),
        PACE,
        &[
            "#[derive(Clone, Copy, Debug, PartialEq, Default)] pub struct PaceInputs",
            "#[derive(Clone, Debug)] pub struct Pace",
            "#[must_use] pub const fn new",
        ],
    );
}

#[test]
fn step_run_against_its_target() {
    check_with(
        "step_run",
        &expand(STEP, None),
        STEP_RUN,
        &[
            // a known field is a constant of its alternative, a computed one a `const fn`
            "pub const KIND: &'static str = \"inc\";",
            "pub const KIND: &'static str = \"dbl\";",
            "pub const fn result(self) -> i64",
            // the choice's fields match and delegate; the struct reads them
            "pub const fn kind(self) -> &'static str",
            "Step::Inc(_) => Inc::KIND",
            "Step::Inc(s) => s.result()",
            "step.result()",
            "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)] pub struct RunInputs",
        ],
    );
}

#[test]
fn monitor_against_its_target() {
    check_with(
        "monitor",
        &example("sensor", "sensor.graph"),
        MONITOR,
        &[
            // the program's names for its pools, their sizes named constants
            "pub type Window = graph_std::PoolVec<u16, WINDOW_LEN>;",
            "pub const WINDOW_LEN: usize = 8;",
            "pub type Events = graph_std::PoolVec<Event, EVENTS_LEN>;",
            "pub samples: Window",
            // the bound the `u32` sum relies on, checked when compiling
            "const _: () = assert!(WINDOW_LEN as u64 * u16::MAX as u64 <= u32::MAX as u64);",
            // the known event lists built when compiling
            "const { <Events>::new() }",
            "const { <Events>::from_array([",
        ],
    );
}

#[test]
fn page_against_its_target() {
    check_with(
        "page",
        &example("reactive_page", "page.graph"),
        PAGE,
        &[
            // every known node built when compiling, a choice of two known ones a choice of
            // two constants
            "const { Node::Close(Close {",
            "} else { const { Node::Open(Open {",
            "::std::borrow::Cow::Owned(",
            "#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)] pub struct PageInputs",
        ],
    );
}

#[test]
fn scale_counter_against_its_target() {
    check_with(
        "scale_counter",
        &expand(SCALE_ACC, None),
        SCALE_COUNTER,
        &["#[derive(Clone, Copy, Debug, PartialEq, Default)] pub struct ScaleInputs"],
    );
}

#[test]
fn clamp_against_its_target() {
    check_with(
        "clamp",
        &expand(CLAMP, None),
        CLAMP_CEILING,
        &[
            // refusals named for what fails, written once
            "pub const VALUE_NOT_INT8: Mismatch = Mismatch::at(",
            "pub const LEFT_EMPTY: Mismatch",
            "pub const SMALL_NOT_INT8: Mismatch",
            "pub const N_NOT_POSITIVE: Mismatch",
            "return Err(Self::VALUE_NOT_INT8);",
            // a range test is a range pattern, a match on ranges range arms
            "matches!(p0, -128..=127)",
            "-128..=127 => (n as i8),",
            "128.. => 127i8,",
            // what makes `wrapping_rem` exact, checked when compiling
            "const _: () = assert!(i32::MIN.wrapping_rem(-1) == 0);",
            // `Default` exactly where the default inputs pass the door
            "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)] pub struct ClampInputs",
            "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)] pub struct RoomInputs",
            "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)] pub struct SInputs",
        ],
    );
}

// The ceilings: where the generator is today (TARGETS_ROUND_A1.md), lowered as it comes
// closer to its targets.
const PACE: f64 = 1.14;
const STEP_RUN: f64 = 0.95;
const MONITOR: f64 = 1.20;
const PAGE: f64 = 1.54;
const SCALE_COUNTER: f64 = 1.18;
const CLAMP_CEILING: f64 = 1.20;
