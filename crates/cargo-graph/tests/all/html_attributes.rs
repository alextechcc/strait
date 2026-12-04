//! `cargo graph html-attributes`: `html.graph`'s table of the attributes and events HTML knows,
//! written from the snapshot of the standard in `crates/graph-html/standard/` (OPEN_QUESTIONS
//! 133). The table committed is what the snapshot gives, and the browser's events the library
//! names (`Click`, `KeyDown`, …) are events every HTML element takes.

use std::path::{Path, PathBuf};
use std::process::Command;

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../graph-html")
}

#[test]
fn the_committed_table_is_what_the_standard_gives() {
    let out = Command::new(env!("CARGO_BIN_EXE_cargo-graph"))
        .args(["html-attributes", "--check"])
        .arg(folder())
        .output()
        .expect("cargo-graph runs");
    assert!(
        out.status.success(),
        "not what the snapshot of the standard gives (run `cargo graph html-attributes`):\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn the_browser_events_the_library_names_are_the_standards() {
    let html = std::fs::read_to_string(folder().join("html.graph")).unwrap();
    let start = html.find("html_events: [").expect("the table names the events");
    let events = &html[start..start + html[start..].find("];").unwrap()];
    // the library's kinds of what the browser reports (`BrowserEvent`), by the browser's names
    for name in ["click", "dblclick", "input", "change", "keydown", "submit", "focusout"] {
        assert!(events.contains(&format!("\"{name}\"")), "`{name}` is no event the standard gives HTML elements");
    }
    // and no event handler attribute is an attribute of the table
    let table = &html[html.find("html_attributes: {").unwrap()..start];
    assert!(!table.contains("    onclick"), "the table holds `onclick`");
}
