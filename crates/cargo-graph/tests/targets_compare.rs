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
];

fn check(name: &str, code: &str, ceiling: f64) {
    for bad in FORBIDDEN {
        assert!(!code.contains(bad), "{name}: `{bad}` in\n{code}");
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
    check("pace", &example("units_book", "units.graph"), 1.16);
}

#[test]
fn step_run_against_its_target() {
    check("step_run", &expand(STEP, None), 0.93);
}

#[test]
fn monitor_against_its_target() {
    check("monitor", &example("sensor", "sensor.graph"), 1.30);
}

#[test]
fn page_against_its_target() {
    check("page", &example("reactive_page", "page.graph"), 1.67);
}

#[test]
fn scale_counter_against_its_target() {
    check("scale_counter", &expand(SCALE_ACC, None), 1.25);
}

#[test]
fn clamp_against_its_target() {
    check("clamp", &expand(CLAMP, None), 1.29);
}
