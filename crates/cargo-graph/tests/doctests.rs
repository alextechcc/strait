//! `cargo graph test`: the examples in the doc comments of every file the repository ships
//! (the library, `units.graph`, …) hold, so the docs never rot; and an example that says
//! something false fails, naming what it said and what is so.

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn every_shipped_example_holds() {
    let out = Command::new(env!("CARGO_BIN_EXE_cargo-graph"))
        .arg("test")
        .current_dir(root())
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{text}\n{}", String::from_utf8_lossy(&out.stderr));
    let passed = |file: &str| text.lines().filter(|l| l.starts_with(&format!("test {file}")) && l.ends_with("ok")).count();
    assert!(passed("the library") >= 10, "the library's examples:\n{text}");
    assert!(passed("./crates/graph/examples/units/units.graph") >= 3, "units.graph's examples:\n{text}");
}

#[test]
fn a_false_example_fails() {
    let dir = std::env::temp_dir().join(format!("graph-doctest-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("sq.graph");
    std::fs::write(
        &file,
        "//! Squares.\n\n/// ```\n/// (Sq & { side: 3 }).area  // => 9\n/// (Sq & { side: 2 }).area  // => 5\n/// ```\nSq: { side: Int32, area: side * side };\n",
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_cargo-graph"))
        .arg("test")
        .arg(&file)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    std::fs::remove_dir_all(&dir).ok();
    assert!(!out.status.success(), "{text}");
    assert!(text.contains("sq.graph: Sq, example 1 ... FAILED"), "{text}");
    assert!(text.contains("line 2: `(Sq & { side: 2 }).area` is `4`, not `5`"), "{text}");
    assert!(text.contains("doc tests: 0 passed; 1 failed"), "{text}");
}
