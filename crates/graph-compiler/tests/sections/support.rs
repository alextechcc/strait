//! Helpers shared by the book's conformance tests (the modules of `sections/`, and the tests
//! of `crates/graph/tests` that read values, through `#[path]`). Each test compiles a small program in the book's
//! notation with `graph_compiler::book::compile_book` and asks for a value with `show`.
//!
//! Asking for a value is a place where the value is needed (book section 3), so a name
//! whose set is empty gives an error there. `fails` accepts that error either from
//! `compile_book` or from `show`, since the book puts the error "where a value is needed",
//! which the compiler may find while building. `does_not_build` is for the book's claims
//! that something "does not build" at all.
//!
//! An error with the code `E-UNSUPPORTED` (not built yet) or `E-SYNTAX` never counts as the
//! failure a test expects: the programs here are meant to be well formed, and a test must
//! not pass only because something is missing.

#![allow(dead_code)]

use graph_compiler::book::{BookProgram, Error};

/// Codes that never count as the expected failure of a well-formed program.
fn is_not_a_real_failure(e: &Error) -> bool {
    e.code == "E-UNSUPPORTED" || e.code == "E-SYNTAX"
}

/// Keeps the slow tests of a test binary to one at a time (each takes this first). The
/// evaluator's memory budget (`GRAPH_MAX_MEMORY_MB`, `eval::Budget`) reads the memory of the
/// whole process, and a slow test may grow towards it (work without end, a set that mentions
/// itself): beside it, another slow test would stop with `E-TOO-BIG` for memory that is not
/// its own, or not, by how the two happen to overlap.
pub fn alone() -> std::sync::MutexGuard<'static, ()> {
    static ALONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ALONE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Runs a heavy test in a process of its own: memory an earlier test of this binary left
/// behind (the allocator keeps it) counts against the evaluator's memory budget and the
/// 3 GB scope, and a test that reads a whole library file needs about 1.5 GB by itself.
/// Called first in the test, with its full path (`parse_graph::slow::parse_graph_reads_itself`):
/// in the binary cargo started, it runs the test again in a child, one heavy test at a time,
/// passes its output through, and returns `false` (the caller returns); in the child it
/// returns `true` and the test runs.
pub fn in_own_process(test: &str) -> bool {
    const CHILD: &str = "GRAPH_TEST_OWN_PROCESS";
    if std::env::var(CHILD).as_deref() == Ok(test) {
        return true;
    }
    let _one = alone();
    let out = std::process::Command::new(std::env::current_exe().expect("the test binary"))
        .args([test, "--exact", "--ignored", "--nocapture", "--test-threads=1"])
        .env(CHILD, test)
        .output()
        .expect("the test binary runs again");
    print!("{}", String::from_utf8_lossy(&out.stdout));
    eprint!("{}", String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "{test} failed in its own process ({})", out.status);
    false
}

/// Compiles `src`, panicking with the error if it does not build.
pub fn program(src: &str) -> BookProgram {
    source(src)
        .evaluate()
        .unwrap_or_else(|e| panic!("does not build: {e}\n--- program ---\n{src}"))
}

/// Asserts that `src` builds.
pub fn builds(src: &str) {
    program(src);
}

/// The value at `path`, as the language writes it. Panics with the error if there is none.
pub fn value(src: &str, path: &str) -> String {
    program(src)
        .show(path)
        .unwrap_or_else(|e| panic!("`{path}` has no value: {e}\n--- program ---\n{src}"))
}

/// Asserts that the value at `path` is shown as `expected`.
#[track_caller]
pub fn shows(src: &str, path: &str, expected: &str) {
    assert_eq!(
        value(src, path),
        expected,
        "value of `{path}`\n--- program ---\n{src}"
    );
}

/// Asserts that the Bool at `path` is `true`. Used for checks written inside the language,
/// such as `ok: box_area == 3f64;`.
#[track_caller]
pub fn holds(src: &str, path: &str) {
    shows(src, path, "true");
}

/// The set the value at `path` is known to be in, as text.
pub fn type_of(src: &str, path: &str) -> String {
    program(src)
        .type_of(path)
        .unwrap_or_else(|e| panic!("`{path}` has no known set: {e}\n--- program ---\n{src}"))
}

/// Asserts that the value at `path` is not there to be had: the program does not build,
/// or asking for `path` gives an error (an empty set where a value is needed).
#[track_caller]
pub fn fails(src: &str, path: &str) {
    match source(src).evaluate() {
        Err(e) => assert!(
            !is_not_a_real_failure(&e),
            "expected `{path}` to fail for a reason in the book, got {e}\n--- program ---\n{src}"
        ),
        Ok(p) => match p.show(path) {
            Ok(v) => panic!("expected `{path}` to have no value, got `{v}`\n--- program ---\n{src}"),
            Err(e) => assert!(
                !is_not_a_real_failure(&e),
                "expected `{path}` to fail for a reason in the book, got {e}\n--- program ---\n{src}"
            ),
        },
    }
}

/// Asserts that `src` does not build, for a reason in the book (not a syntax error).
#[track_caller]
pub fn does_not_build(src: &str) {
    match source(src).evaluate() {
        Ok(_) => panic!("expected the program not to build\n--- program ---\n{src}"),
        Err(e) => assert!(
            !is_not_a_real_failure(&e),
            "expected a refusal for a reason in the book, got {e}\n--- program ---\n{src}"
        ),
    }
}

/// Asserts that `src` is refused for any reason, a syntax error included (for words the
/// language keeps for itself, and the like).
#[track_caller]
pub fn rejected(src: &str) {
    match source(src).evaluate() {
        Ok(_) => panic!("expected the program to be refused\n--- program ---\n{src}"),
        Err(e) => assert!(
            e.code != "E-UNSUPPORTED",
            "expected a refusal, got `not built`: {e}\n--- program ---\n{src}"
        ),
    }
}

/// A program here: its `include`s read from disk, as `graph!` reads them.
pub fn source(src: &str) -> graph_compiler::Source<'_> {
    graph_compiler::Source::text(src)
}

/// `pace` of section 11 (`examples/units_book/pace.graph`), which includes the units library,
/// included.
pub fn pace() -> String {
    let pace = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../graph/examples/units_book/pace.graph"
    );
    format!("include {pace:?};\n")
}

/// The units library of section 11 (`examples/units/units.graph`), included.
pub fn units() -> String {
    // the same path from `crates/graph-compiler` and from `crates/graph`
    let units = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../graph/examples/units/units.graph"
    );
    format!("include {units:?};\n")
}
