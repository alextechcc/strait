//! Doc tests: the examples of a file's doc comments, run (`cargo graph test`), so that what
//! the docs say stays true. The conventions are `graph_compiler::book::docs`'s (and the
//! book's, section 2, "Doc comments"):
//!
//! - an example is a fenced code block with no info string, or `graph`;
//! - it is written as in a cell of a notebook that includes the file (`include "units.graph";`
//!   is put before it; the library's own examples need nothing);
//! - its statements must build together with the file, and each line
//!   `question // => answer` must be answered `answer` by the REPL (`// => error E-CODE`: an
//!   error with that code);
//! - a block marked `refused` must not build; `ignore`, `text` and other languages are not
//!   run.

use crate::repl::{Files, Repl};
use graph_compiler::book::docs::{self, Example};
use std::path::{Path, PathBuf};

/// What one example did.
#[derive(Clone, Debug)]
pub struct Outcome {
    /// Where its doc comment is: the file's overview (`None`), a name, or `name.field`.
    pub of: Option<String>,
    /// Which example of that doc comment (from 1).
    pub number: usize,
    /// Its checks that held, and why it failed, if it did.
    pub checks: usize,
    pub failure: Option<String>,
}

impl Outcome {
    pub fn passed(&self) -> bool {
        self.failure.is_none()
    }
    /// `units.graph: Pace, example 2`, for a report.
    pub fn label(&self, file: &str) -> String {
        format!(
            "{file}: {}, example {}",
            self.of.as_deref().unwrap_or("the file's doc"),
            self.number
        )
    }
}

/// Runs the examples of a file on disk. The library (`prelude.graph`, which every program
/// has without including it) is run with `library: true`.
pub fn run_file(path: &Path, library: bool) -> Result<Vec<Outcome>, String> {
    let src = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_string();
    let base = if library {
        String::new()
    } else {
        format!("include \"{name}\";\n")
    };
    run_text(&src, &base, Files::Read, path.parent().map(Path::to_path_buf))
}

/// Runs the examples of a file's text, each written after `base` (the `include` of the file).
pub fn run_text(
    src: &str,
    base: &str,
    files: Files,
    dir: Option<PathBuf>,
) -> Result<Vec<Outcome>, String> {
    // a file with no doc comment has no examples, whatever it is (a notebook's cells end
    // with questions, which a file of statements does not)
    let documented = src.lines().map(str::trim_start).any(|l| {
        l.starts_with("//!") || (l.starts_with("///") && !l.starts_with("////"))
    });
    if !documented {
        return Ok(vec![]);
    }
    let d = docs::file_docs(src)?;
    let mut out = Vec::new();
    let mut count: Vec<(Option<String>, usize)> = Vec::new();
    for (of, ex) in docs::all_examples(&d) {
        let number = match count.iter_mut().find(|(o, _)| *o == of) {
            Some((_, n)) => {
                *n += 1;
                *n
            }
            None => {
                count.push((of.clone(), 1));
                1
            }
        };
        if !ex.runs() {
            continue;
        }
        let (checks, failure) = run_example(&ex, base, files, dir.clone());
        out.push(Outcome {
            of,
            number,
            checks,
            failure,
        });
    }
    Ok(out)
}

/// Runs one example: how many checks held, and the first failure.
pub fn run_example(
    ex: &Example,
    base: &str,
    files: Files,
    dir: Option<PathBuf>,
) -> (usize, Option<String>) {
    let program = format!("{base}{}\n", ex.statements());
    let built = Repl::with_source_at(&program, files, dir);
    if ex.refused() {
        return match built {
            Ok(_) => (0, Some("it builds, but is marked `refused`".into())),
            Err(_) => (1, None),
        };
    }
    let mut repl = match built {
        Ok(r) => r,
        Err(e) => return (0, Some(format!("it does not build: {e}"))),
    };
    let mut held = 0;
    for (k, question, answer) in ex.checks() {
        let got = repl.line(&question);
        let ok = if answer.starts_with("error") {
            got.starts_with(&answer)
        } else {
            got.trim() == answer
        };
        if !ok {
            return (
                held,
                Some(format!(
                    "line {}: `{question}` is `{}`, not `{answer}`",
                    k + 1,
                    got.trim()
                )),
            );
        }
        held += 1;
    }
    (held, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = r#"//! A file with examples.
//!
//! ```
//! (Sq & { side: 3 }).area  // => 9
//! ```

/// A square.
///
/// ```
/// big: Sq & { side: 10 };
/// big.area  // => 100
/// ```
///
/// What is wrong says so:
///
/// ```refused
/// bad: Sq & { side: "three" };
/// ```
///
/// ```text
/// not run
/// ```
Sq: { side: Int32, area: side * side };
"#;

    // (the file's own text stands in for its `include`, which reads no files here)
    #[test]
    fn examples_that_hold_pass() {
        let out = run_text(FILE, FILE, Files::Refused, None).unwrap();
        assert_eq!(out.len(), 3, "{out:?}");
        assert!(out.iter().all(Outcome::passed), "{out:?}");
        assert_eq!(out.iter().map(|o| o.checks).sum::<usize>(), 3);
        assert_eq!(out[1].label("sq.graph"), "sq.graph: Sq, example 1");
    }

    #[test]
    fn an_example_that_says_something_false_fails() {
        let wrong = FILE.replace("big.area  // => 100", "big.area  // => 99");
        let out = run_text(&wrong, &wrong, Files::Refused, None).unwrap();
        let failed: Vec<_> = out.iter().filter(|o| !o.passed()).collect();
        assert_eq!(failed.len(), 1);
        assert_eq!(
            failed[0].failure.as_deref(),
            Some("line 2: `big.area` is `100`, not `99`")
        );
        // and a `refused` example that builds fails too
        let builds = FILE.replace("side: \"three\"", "side: 3");
        let out = run_text(&builds, &builds, Files::Refused, None).unwrap();
        assert_eq!(
            out.iter().filter(|o| !o.passed()).count(),
            1,
            "{out:?}"
        );
    }
}
