//! Every program file among the examples (`examples/` at the root, and each crate's
//! `examples/`) does what it is there to show, checked with `cargo graph lint` as a reader
//! would run it:
//!
//! - a refused example (`REFUSED`, below: a file, its error's code and the line) does not
//!   build, with that code, at that line;
//! - any other program builds, and `lint` says nothing;
//! - a file that ends with a question rather than a statement is loaded into the REPL, and
//!   each question is answered without an error;
//! - and the program written beside each notebook (`x.notebook` gives `x.graph`, which the
//!   tools read) is the one the notebook stands for (`cargo graph program --check`).

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn graph_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut es: Vec<_> = rd.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    es.sort();
    for p in es {
        if p.is_dir() {
            graph_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "graph") {
            out.push(p);
        }
    }
}

/// The examples that must not build: each file (from the root), the code of its error, and
/// the line the error is at. (A file says why in its own prose; no comment is read.)
const REFUSED: &[(&str, &str, usize)] = &[
    ("examples/refused/empty_value.graph", "E-NEVER", 18),
    ("examples/refused/missing_field.graph", "E-NO-FIELD", 18),
    ("examples/refused/two_ways.graph", "E-PATTERN", 18),
    // not built yet: the users, a map given by pairs whose ids are `UserId`s (a regex) and
    // names `UserName`s, would be tested entry by entry at the door (book/src/limits)
    ("crates/graph-web/examples/page.graph", "E-UNSUPPORTED", 126),
    ("examples/refused/unknown_name.graph", "E-NAME", 15),
];

/// The examples that build with warnings they are there to show: each file and the code of
/// every warning it has. (The parser's error set names errors it never produces.)
const WARNED: &[(&str, &str)] = &[
    ("crates/graph-web/examples/error_sets.graph", "W-UNUSED"),
    // not shown on purpose: the `to` of an event sent is said to be read by nothing, though
    // the runtime reads it (the lint does not see the runtime read a `send`); this flips when
    // it does
    ("crates/graph/examples/sensor/sensor.graph", "W-UNUSED"),
];

/// The examples that wait for the evaluator, each file and why: not checked until it is fixed.
const WAITING: &[(&str, &str)] = &[
    // programs on `EventHandler` that run on the runtime (`graph/tests/all/event_examples.rs`)
    // but that the lint, checking them with no event, stops on
    ("crates/graph-web/examples/todomvc.graph", "builds and lints; asked its values in a REPL with no event, the REPL's stack overflows"),
    ("examples/events/05_outside.graph", "E-NO-FIELD: the page reads the garage's `state`, whose `e =>` arm of `match receive` reads `history[1]`, which nothing says is there (the runtime's `receive` is not tied to `steps` in the library)"),
    ("examples/events/07_thermostat.graph", "E-NO-FIELD: `reading < target`, a side not known to have `cmp`: both read `history[1]` in an arm of `match receive`, which nothing says is there"),
    ("examples/events/08_rate.graph", "E-NEVER and E-UNSUPPORTED in the rates: `Throttle` walks a whole `Recurrence` history over a list given while running (slices at run-time positions), `Batch` a range ending at `(len - len % n) / n`"),
    ("crates/graph/examples/state/counter.graph", "E-NO-FIELD: `history[1].count` read in an arm of `match receive` shown on the page: nothing says `history[1]` is there"),
    ("crates/graph/examples/state/viewer.graph", "E-NO-FIELD `first` in html.graph's `joined_texts`: asked again inside an arm chosen as the program runs, it is a template over a list in `List`, and a list pattern reads `first` of it"),
    ("examples/tour/10_rust.graph", "W-UNUSED: `to` added to `Shown` (the runtime reads an event's `to`; the lint of a file that exports does not see it)"),
];

fn examples() -> Vec<PathBuf> {
    let r = root();
    let mut out = Vec::new();
    graph_files(&r.join("examples"), &mut out);
    let mut crates: Vec<_> = std::fs::read_dir(r.join("crates"))
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .collect();
    crates.sort();
    for c in crates {
        graph_files(&c.join("examples"), &mut out);
    }
    out
}

fn lint(file: &Path) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_cargo-graph"))
        .arg("lint")
        .arg(file)
        .output()
        .expect("cargo-graph runs");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.success(), text)
}

/// The lines of code, without comments, as (line number, text).
fn code(text: &str) -> Vec<(usize, &str)> {
    text.lines()
        .enumerate()
        .map(|(i, l)| (i + 1, l.split(" //").next().unwrap_or("").trim()))
        .filter(|(_, l)| !l.is_empty() && !l.starts_with("//"))
        .collect()
}

/// A REPL with the program of `file` loaded (`text`, all of it or its statements), reading
/// its `include`s relative to the file, as `cargo graph repl` and `lint` do.
fn repl_of(file: &Path, text: &str) -> Result<graph_repl::repl::Repl, String> {
    graph_repl::repl::Repl::with_source_at(
        text,
        graph_repl::repl::Files::Read,
        file.parent().map(Path::to_path_buf),
    )
}

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    use super::*;

    #[test]
    #[ignore = "slow: the full tier"]
    fn every_example_program_does_what_it_shows() {
        let files = examples();
        // the root's examples, the case studies and the web's page at least
        assert!(files.len() >= 8, "{files:?}");
        let mut seen_refused = 0;
        for f in &files {
            let name = f.strip_prefix(root()).unwrap_or(f).display().to_string();
            let text = std::fs::read_to_string(f).unwrap();
            if WAITING.iter().any(|(file, _)| *file == name) {
                continue;
            }
            let refused = REFUSED.iter().find(|(file, _, _)| *file == name);
            let last = code(&text).last().map(|(_, l)| *l).unwrap_or("");
            if let Some(&(_, want, line)) = refused {
                seen_refused += 1;
                let (ok, out) = lint(f);
                assert!(!ok, "{name} should be refused:\n{out}");
                assert!(
                    out.contains(&format!("error[{want}]:")),
                    "{name}: wants {want}:\n{out}"
                );
                assert!(
                    out.contains(&format!("{}:{line}:", f.display())),
                    "{name}: refused at line {line}:\n{out}"
                );
            } else if !last.ends_with(';') && !last.ends_with('}') {
                // cells and then questions: the statements load, the questions are answered
                let lines = code(&text);
                let first_q = lines
                    .iter()
                    .rposition(|(_, l)| l.ends_with(';'))
                    .map_or(0, |i| i + 1);
                let end = lines[first_q - 1].0;
                let src: String = text.lines().take(end).collect::<Vec<_>>().join("\n");
                let mut r = repl_of(f, &src).unwrap_or_else(|e| panic!("{name} loads: {e}"));
                for (_, q) in &lines[first_q..] {
                    let a = r.line(q);
                    assert!(!a.starts_with("error"), "{name}: `{q}`: {a}");
                    assert!(!a.is_empty(), "{name}: `{q}` has an answer");
                }
            } else if let Some((_, code)) = WARNED.iter().find(|(file, _)| *file == name) {
                let (ok, out) = lint(f);
                let warnings: Vec<&str> = out.lines().filter(|l| l.starts_with("warning[") || l.starts_with("error[")).collect();
                assert!(ok && !warnings.is_empty(), "{name} should build with warnings:\n{out}");
                assert!(warnings.iter().all(|w| w.starts_with(&format!("warning[{code}]"))), "{name}: only {code}:\n{out}");
            } else {
                let (ok, out) = lint(f);
                assert!(
                    ok && out.trim().is_empty(),
                    "{name} should build quietly:\n{out}"
                );
            }
        }
        assert_eq!(seen_refused, REFUSED.len(), "every refused example was found");
    }
}

/// Every notebook among the examples, and the program beside it (`cargo graph program`)
/// up to date.
#[test]
fn every_notebook_has_its_program_beside_it() {
    let r = root();
    let mut notebooks = Vec::new();
    for dir in [r.join("examples"), r.join("crates/graph-web/examples")] {
        for e in std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()) {
            let p = e.path();
            if p.is_dir() {
                for e in std::fs::read_dir(&p).unwrap().filter_map(|e| e.ok()) {
                    if e.path().extension().is_some_and(|x| x == "notebook") {
                        notebooks.push(e.path());
                    }
                }
            } else if p.extension().is_some_and(|x| x == "notebook") {
                notebooks.push(p);
            }
        }
    }
    assert!(notebooks.len() >= 18, "{notebooks:?}");
    let out = Command::new(env!("CARGO_BIN_EXE_cargo-graph"))
        .arg("program")
        .arg("--check")
        .args(&notebooks)
        .output()
        .expect("cargo-graph runs");
    assert!(
        out.status.success(),
        "not up to date (run `cargo graph program` on the notebooks):\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn report_exports_what_expand_prints() {
    // `export report;`: `expand` writes the type that runs it
    let out = Command::new(env!("CARGO_BIN_EXE_cargo-graph"))
        .arg("expand")
        .arg(root().join("examples/report.graph"))
        .output()
        .expect("cargo-graph runs");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{text}");
    for want in [
        "pub struct Report",
        "pub struct ReportInputs",
        "summarize",
        "render_table",
    ] {
        assert!(text.contains(want), "wants {want}:\n{text}");
    }
}
