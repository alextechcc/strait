//! Every program file among the examples (`examples/` at the root, and each crate's
//! `examples/`) does what it is there to show, checked with `cargo graph lint` as a reader
//! would run it:
//!
//! - a refused example (`REFUSED`, below: a file, its error's code and the line) does not
//!   build, with that code, at that line;
//! - any other program builds, and `lint` says nothing;
//! - a file that ends with a question rather than a statement (a notebook's cells, as the
//!   web REPL types them) is loaded into the REPL, and each question is answered without an
//!   error.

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
    // not built yet: a map given by pairs (`prices`) and a list read from the file without
    // being listed (`items`) have no Rust form; this flips when they do (book/src/limits)
    ("crates/graph-web/examples/inputs.graph", "E-UNSUPPORTED", 46),
    // not built yet: the users, a map given by pairs (so no id is there twice), have no
    // Rust form, nor do the comments, a list read from the file without being listed
    ("crates/graph-web/examples/page_notebook.graph", "E-UNSUPPORTED", 104),
    // not built yet: a page that keeps state (a `Reducer`) has no Rust form; this flips
    // when it does (book/src/limits)
    ("crates/graph-web/examples/todomvc.graph", "E-UNSUPPORTED", 310),
    ("examples/refused/unknown_name.graph", "E-NAME", 15),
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

#[test]
fn every_example_program_does_what_it_shows() {
    let files = examples();
    // the root's examples, the case studies and the web's page at least
    assert!(files.len() >= 8, "{files:?}");
    let mut seen_refused = 0;
    for f in &files {
        let name = f.strip_prefix(root()).unwrap_or(f).display().to_string();
        let text = std::fs::read_to_string(f).unwrap();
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
