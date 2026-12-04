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
    ("crates/graph-web/examples/page.graph", "E-UNSUPPORTED", 129),
    ("examples/refused/unknown_name.graph", "E-NAME", 15),
];

/// The examples that build with warnings they are there to show: each file and the code of
/// every warning it has. (The parser's error set names errors it never produces.)
const WARNED: &[(&str, &str)] = &[
    ("crates/graph-web/examples/error_sets.graph", "W-UNUSED"),
];

/// The examples that wait for the evaluator, each file and why: not checked until it is fixed.
/// (none now: `examples/events/06_rows.graph` waited until its lint took 18.5 million steps,
/// under the budget of 20 million: IMPLEMENTATION_LOG, "eval-cost-3")
const WAITING: &[(&str, &str)] = &[];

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
fn report_is_visible_and_expand_prints_it() {
    // `report.build.visible: true;`: `expand` writes the type that runs it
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

#[test]
fn the_thermostat_passes_its_check() {
    // (an element's `with` asked again inside a choice made as the program runs, whose
    // struct combining with itself is not built, failed after its statements and was left
    // being worked out: every field around a read of it was then worked out again at each
    // read, more than the step budget)
    let (ok, text) = lint(&root().join("examples/events/07_thermostat.graph"));
    assert!(ok, "{text}");
}

/// The htmx demo's board, a rule over the list of moves that reads itself at the moves before
/// the newest (`board_after[rest]`), read at a topic: its lint builds quietly, within a step
/// ceiling. (Checked at the set of every list of moves, the rule
/// was worked out again at each tail with no end, `E-TOO-BIG` after 20 million steps; then,
/// read as the set it says, its rows read their words with `said[k]`, which may be `None` to
/// whatever reads it, and the page's walk of them did not build.)
#[test]
fn the_htmx_demo_board_lints_quietly_within_its_steps() {
    let out = Command::new(env!("CARGO_BIN_EXE_cargo-graph"))
        .arg("lint")
        .arg(root().join("crates/htmx-demo/src/board.graph"))
        .env("GRAPH_MAX_STEPS", "3000000")
        .output()
        .expect("cargo-graph runs");
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success() && text.trim().is_empty(), "{text}");
}

#[test]
fn the_event_test_programs_lint_quietly() {
    // (a watcher's `match event { c: Changed => …, Init => … }` covers what it hears: the
    // `Changed`s of the value it watches, and `Init`; an event's `to` is read by the runtime)
    let dir = root().join("crates/graph/tests/programs/events");
    let mut files = Vec::new();
    graph_files(&dir, &mut files);
    assert!(files.len() >= 10, "{files:?}");
    for f in &files {
        // (the page of rows, `events/page.rs`'s program, is not run by the evaluator yet: an
        // element reading its holder's field that reads the element's events is `E-TOO-BIG`,
        // TODO.md, "The page's lowering")
        if f.ends_with("page.graph") {
            continue;
        }
        let (ok, out) = lint(f);
        // (`log_all` is the program `W-KEEPS-ALL` is shown on: that warning, and only it)
        if f.ends_with("log_all.graph") {
            assert!(ok && out.contains("W-KEEPS-ALL") && out.matches("warning[").count() == 1, "{out}");
            continue;
        }
        assert!(ok && out.trim().is_empty(), "{} should build quietly:\n{out}", f.display());
    }
}

#[test]
fn todomvc_is_checked_with_no_event() {
    // (asked before any event, its filter and theme are worked out, and its list, what is
    // left to do and the page get past `reversed` of the events, a list given while running,
    // which is built; what stops them now is the next thing not built, `id[k]` with a key
    // given while running, TODO.md)
    let f = root().join("crates/graph-web/examples/todomvc.graph");
    let (ok, out) = lint(&f);
    assert!(ok && out.trim().is_empty(), "todomvc should build quietly:\n{out}");
    let text = std::fs::read_to_string(&f).unwrap();
    let p = graph_compiler::Source::text(&text)
        .relative_to(f.parent().map(Path::to_path_buf))
        .evaluate()
        .unwrap_or_else(|e| panic!("{e}"));
    for path in ["todomvc.filter", "todomvc.theme"] {
        if let Err(e) = p.type_of(path) {
            panic!("`{path}` with no event: {e}");
        }
    }
    for path in ["todomvc.left", "todomvc.todos", "todomvc.added", "todomvc.html"] {
        if let Err(e) = p.type_of(path) {
            assert!(!e.to_string().contains("reversed"), "`{path}` with no event: {e}");
        }
    }
}

#[test]
fn a_handler_with_no_init_arm_is_refused() {
    // its `match event` leaves out `Init`, its first event, so it has no value at the start
    // and the program would not start: the lint says so, as the runtime does
    let dir = std::env::temp_dir().join(format!("cargo-graph-init-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("echo.graph");
    std::fs::write(
        &f,
        "Ping: { id }; Pong: { id };\npager: Entity: { id };\necho: EventHandler: { id, send: match event { _: Ping => Pong: { to: pager } } };\n",
    )
    .unwrap();
    let (ok, out) = lint(&f);
    std::fs::remove_dir_all(&dir).ok();
    assert!(!ok, "{out}");
    assert!(out.contains("error[E-MATCH]") && out.contains("{ id: Init }"), "{out}");
}
