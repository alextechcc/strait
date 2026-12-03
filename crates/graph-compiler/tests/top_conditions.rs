//! A condition narrows the names it mentions, at the top of a file as in braces (book,
//! "Conditions"; OPEN_QUESTIONS, "a condition at the top of a file narrows, as one in braces
//! does"): `a.b.c: X` is a piece of `a`, `a: { b: { c: X } }`, with `X` read where the
//! condition is written.

use graph_compiler::book::include::Files;
use graph_compiler::book::{BookProgram, Error};
use graph_compiler::Source;

fn compile(src: &str) -> Result<BookProgram, Error> {
    Source::text(src).files(Files::Read).evaluate()
}

fn show(src: &str, name: &str) -> String {
    let p = compile(src).unwrap_or_else(|e| panic!("{e}\n{src}"));
    p.show(name).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn error(src: &str) -> String {
    match compile(src) {
        Ok(_) => panic!("builds: {src}"),
        Err(e) => format!("{}: {}", e.code, e.message),
    }
}

const FIB: &str = "fib: { n: Int32, optim: { memoize: Bool } };\n";

#[test]
fn a_path_at_the_top_narrows_the_name() {
    let src = format!("{FIB}fib.optim: {{ memoize: true }};\nx: fib.optim.memoize;\n");
    assert_eq!(show(&src, "x"), "true");
    // a longer path, and the same as the statement it stands for
    let src = format!("{FIB}fib.optim.memoize: true;\nx: fib.optim.memoize;\n");
    assert_eq!(show(&src, "x"), "true");
    let piece = format!("{FIB}fib: {{ optim: {{ memoize: true }} }};\nx: fib.optim.memoize;\n");
    assert_eq!(show(&piece, "x"), "true");
    // what reads the name sees the narrowed value, given its other fields
    let src = format!("{FIB}fib.optim.memoize: false;\nx: (fib: {{ n: 3 }}).optim.memoize;\n");
    assert_eq!(show(&src, "x"), "false");
    // the order of the statements means nothing
    let src = format!("fib.optim.memoize: true;\nx: fib.optim.memoize;\n{FIB}");
    assert_eq!(show(&src, "x"), "true");
}

#[test]
fn a_path_in_braces_narrows_the_field() {
    let src = "s: { fib: { n: Int32, optim: { memoize: Bool } }, fib.optim: { memoize: true }, \
               x: fib.optim.memoize };\ny: s.x;\n";
    assert_eq!(show(src, "y"), "true");
}

#[test]
fn the_right_is_read_where_the_condition_is_written() {
    // `p.x: x` is `p`'s `x` being the file's `x`, not `{ x: x }` reading itself
    let src = "p: { x: Int32, y: Int32 };\nx: 4;\np.x: x;\nq: p.x;\n";
    assert_eq!(show(src, "q"), "4");
}

#[test]
fn a_condition_that_leaves_nothing_does_not_build() {
    let e = error(&format!("{FIB}fib.optim.memoize: 3;\n"));
    assert!(e.starts_with("E-NEVER: the condition `fib.optim.memoize: 3` does not hold"), "{e}");
    let e = error("Rect: { w: Int32, h: Int32, area: w * h };\nr: Rect: { w: 3, h: 4 };\nr.area: 13;\n");
    assert_eq!(
        e,
        "E-NEVER: the condition `r.area: 13` does not hold: `r.area` is `12`, but it needs to be in the set `13`"
    );
    // one that holds says nothing new
    let ok = "Rect: { w: Int32, h: Int32, area: w * h };\nr: Rect: { w: 3, h: 4 };\nr.area: 12;\n";
    assert_eq!(show(ok, "r.area"), "12");
}

#[test]
fn what_cannot_be_narrowed_is_checked() {
    // a list's library field: checked, as before
    assert!(compile("xs: [1, 2, 3];\nxs.len: 3;\n").is_ok());
    let e = error("xs: [1, 2, 3];\nxs.len: 4;\n");
    assert!(e.contains("the condition `xs.len: 4` does not hold"), "{e}");
    // a condition that is not a path: checked, not solved backwards
    assert!(compile("used: 3;\nlimit: 10;\nused <= limit: true;\n").is_ok());
    let e = error("b: Int32;\nb + 1: 10;\n");
    assert!(e.contains("cannot see that the condition `b + 1: 10` holds"), "{e}");
}

#[test]
fn a_path_to_a_field_the_struct_lacks_adds_it() {
    // as `fib: { extra: { depth: 3 } }` would
    let src = format!("{FIB}fib.extra.depth: 3;\ny: fib.extra.depth;\n");
    assert_eq!(show(&src, "y"), "3");
    // a path through `build` says how the name is made, not what its values are: a setting
    // of `App`, which narrows nothing (`settings.rs`)
    let src = "App: { n: Int32, total: n * 2 };\nApp.build.memoize: Memoized;\nk: [f for [f, _] in App];\n";
    assert_eq!(show(src, "k"), "[\"n\", \"self\", \"total\"]");
    // no field is the compiler's (OPEN_QUESTIONS 131): `graph` is a name like any other, and
    // the path adds it
    assert_eq!(show("p: { x: 3 };\np.graph: [1];\ny: p.graph;\n", "y"), "[1]");
}

fn dir() -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("graph-top-conditions-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn across_files_a_condition_narrows_the_name_it_starts_at() {
    let d = dir();
    // a condition in an included file narrows that file's name, for every file that reads it
    let tuned = d.join("tuned.graph");
    std::fs::write(&tuned, format!("{FIB}fib.optim.memoize: true;\n")).unwrap();
    let src = format!("include {:?};\nx: fib.optim.memoize;\n", tuned.display().to_string());
    assert_eq!(show(&src, "x"), "true");
    // the including file adds a piece to the included definition, for the whole program, as
    // a library adds a rule to the prelude's `operators.mul` (book, "Conditions"; OPEN_QUESTIONS
    // 139, option C)
    let plain = d.join("plain.graph");
    std::fs::write(&plain, FIB).unwrap();
    let src = format!("include {:?};\nfib.optim.memoize: true;\nx: fib.optim.memoize;\n", plain.display().to_string());
    assert_eq!(show(&src, "x"), "true");
    // and one that leaves nothing does not build
    let src = format!("include {:?};\nfib.optim.memoize: true;\nfib.optim.memoize: false;\nx: fib.optim.memoize;\n", plain.display().to_string());
    assert!(compile(&src).is_err());
    // a condition that holds of an included name is checked and builds
    let set = d.join("set.graph");
    std::fs::write(&set, "fib: { optim: { memoize: true } };\n").unwrap();
    let src = format!("include {:?};\nfib.optim.memoize: true;\n", set.display().to_string());
    assert!(compile(&src).is_ok());
    // an included file cannot see the names of the file that includes it
    let blind = d.join("blind.graph");
    std::fs::write(&blind, "fib.optim.memoize: true;\n").unwrap();
    let src = format!("include {:?};\n{FIB}", blind.display().to_string());
    let e = error(&src);
    assert!(e.starts_with("E-NAME"), "{e}");
}
