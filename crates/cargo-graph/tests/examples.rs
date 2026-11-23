//! Every program file among the examples (`examples/` at the root, and each crate's
//! `examples/`) does what it is there to show, checked with `cargo graph lint` as a reader
//! would run it:
//!
//! - a file with a line marked `// refused: E-…` does not build, with that code, at that line
//!   (exactly one such line per file);
//! - any other program builds, and `lint` says nothing;
//! - a file that ends with a question rather than a statement (a notebook's cells, as the
//!   web REPL types them) is loaded into the REPL, and each question is answered without an
//!   error;
//! - a statement that says what it shows, `name: …;   // => answer` (the literate examples,
//!   the tour first), is loaded into the REPL, and `name` is answered exactly so; and the
//!   examples of the prose (`//!` code blocks, `question // => answer`) hold, as `cargo graph
//!   test` runs them.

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

/// The statements that say what they show: each line `name: …;   // => answer`, as (name,
/// answer).
fn answers(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .filter_map(|l| {
            let (code, answer) = l.split_once("// =>")?;
            let (name, _) = code.split_once(':')?;
            let name = name.trim();
            let plain = !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_');
            (plain && code.trim_end().ends_with(';'))
                .then(|| (name.to_string(), answer.trim().to_string()))
        })
        .collect()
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
        let refused: Vec<(usize, &str)> = text
            .lines()
            .enumerate()
            .filter_map(|(i, l)| Some((i + 1, l.split("// refused: ").nth(1)?.trim())))
            .collect();
        let last = code(&text).last().map(|(_, l)| *l).unwrap_or("");
        if let [(line, want)] = refused[..] {
            seen_refused += 1;
            let (ok, out) = lint(f);
            assert!(!ok, "{name} should be refused:\n{out}");
            assert!(
                out.contains(&format!("error {want}:")),
                "{name}: wants {want}:\n{out}"
            );
            assert!(
                out.contains(&format!("{}:{line}:", f.display())),
                "{name}: refused at line {line}:\n{out}"
            );
        } else if !refused.is_empty() {
            panic!("{name}: one `// refused:` line per file, since a program stops at its first");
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
    assert!(seen_refused >= 3, "the refused examples were found");
}

#[test]
fn the_tour_answers_as_its_comments_say() {
    let dir = root().join("examples/tour");
    let mut files = Vec::new();
    graph_files(&dir, &mut files);
    assert!(files.len() >= 9, "{files:?}");
    let mut wrong = Vec::new();
    for f in examples() {
        let text = std::fs::read_to_string(&f).unwrap();
        let name = f.strip_prefix(root()).unwrap_or(&f).display().to_string();
        let qs = answers(&text);
        // the prose's examples, as `cargo graph test` runs them
        let outcomes = graph_repl::doctest::run_file(&f, false)
            .unwrap_or_else(|e| panic!("{name}: its docs: {e}"));
        for o in &outcomes {
            if let Some(why) = &o.failure {
                wrong.push(format!("{}: {why}", o.label(&name)));
            }
        }
        if f.starts_with(&dir) {
            let checks: usize = outcomes.iter().map(|o| o.checks).sum();
            assert!(
                qs.len() + checks >= 4,
                "{name}: the tour says what its statements show, and asks questions in its prose"
            );
        }
        if qs.is_empty() {
            continue;
        }
        let mut r = repl_of(&f, &text).unwrap_or_else(|e| panic!("{name} loads: {e}"));
        for (q, want) in qs {
            let got = r.line(&q);
            if got != want {
                wrong.push(format!("{name}: `{q}` is `{got}`, not `{want}`"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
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
