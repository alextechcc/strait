//! `// silence: W-…` (book: When a program does not build, "Silencing a warning"): a comment
//! at the end of a line names warnings the compiler does not give for that line. A warning is
//! on the line its place starts at (the line its `-->` names). Every warning goes through
//! here (`BookProgram::warnings`), so the comment works the same in `cargo graph lint`, the
//! REPL and the notebook. A comment that silences nothing is itself warned about
//! (`W-SILENCE-UNUSED`): an id the compiler does not give, one not given on that line, a
//! comment naming no id, or one on a line with no code.

use super::Error;
use graph_syntax::book as ast;

/// Every warning the compiler gives, with what it is about (the book's warnings page lists
/// them; a test checks that every `W-` code the compiler writes is here).
pub const WARNINGS: &[(&str, &str)] = &[
    ("W-ARM-NEVER", "an arm of a match that is never taken"),
    ("W-FLOAT-ORDER", "a sum of floats a struct that says `build.parallel: Parallel` works out at once"),
    ("W-KEEPS-ALL", "a walk of the whole of a list that grows as the program runs, so every member of it is kept"),
    ("W-COPY-HIDES", "a field copied with `..x` that hides a name outside the braces"),
    ("W-PATTERN-NEW-NAME", "a pattern that makes a new name one slip from a name in scope"),
    ("W-PATTERN-READS", "a name in a pattern that is read where a new name may have been meant"),
    ("W-RANGE-MEMBER", "`[e..]` in a pattern, a range from `e`, where `[e, ..]` may have been meant"),
    ("W-READS-ITSELF", "a field that reads itself"),
    ("W-RUST-NAME", "a Rust item named otherwise than the program's name"),
    ("W-SILENCE-UNUSED", "a `// silence:` comment that silences nothing"),
    ("W-TUNING-MEANING", "a tuning file that narrows something other than a struct's `build` settings"),
    ("W-UNUSED", "a field added with `:` that nothing reads"),
    ("W-VALUE-READ", "a definition narrowed in place and read for its `value`, where a rule read at its inputs is meant"),
];

/// `warnings` without those a `// silence:` comment of the program names, then a
/// `W-SILENCE-UNUSED` for each id that silenced nothing.
pub(crate) fn silenced(warnings: Vec<Error>, silences: &[ast::Silence]) -> Vec<Error> {
    if silences.is_empty() {
        return warnings;
    }
    let mut used: Vec<Vec<bool>> = silences.iter().map(|s| vec![false; s.ids.len()]).collect();
    let mut out: Vec<Error> = warnings
        .into_iter()
        .filter(|w| {
            if !w.has_place() {
                return true;
            }
            let (line, file) = (w.line(), w.at.file());
            for (k, s) in silences.iter().enumerate() {
                if s.alone || s.line != line || s.at.file() != file {
                    continue;
                }
                if let Some(j) = s.ids.iter().position(|id| id == w.code) {
                    used[k][j] = true;
                    return false;
                }
            }
            true
        })
        .collect();
    for (k, s) in silences.iter().enumerate() {
        if s.alone {
            out.push(
                Error::new(
                    "W-SILENCE-UNUSED",
                    s.at,
                    format!("the `// silence:` comment on line {} is on a line of its own, so it silences nothing", s.line),
                )
                .with_because("a `// silence:` comment silences the warnings of the line it ends")
                .with_help("write it at the end of the line the warning points at"),
            );
            continue;
        }
        if s.ids.is_empty() {
            out.push(
                Error::new("W-SILENCE-UNUSED", s.at, "this line's `// silence:` comment names no warning")
                    .with_help("name the warnings it silences, comma separated: `// silence: W-UNUSED`"),
            );
            continue;
        }
        for (j, id) in s.ids.iter().enumerate() {
            if !used[k][j] {
                out.push(unused(id, s.at));
            }
        }
    }
    out
}

/// `warnings` (already `silenced`) with `late`, warnings found after them (the lowering's
/// `W-FLOAT-ORDER`): those a `// silence:` comment names are left out, and the
/// `W-SILENCE-UNUSED` the comment was given before they were found is taken back.
pub(crate) fn with_late(warnings: Vec<Error>, late: Vec<Error>, silences: &[ast::Silence]) -> Vec<Error> {
    let mut taken_back: Vec<(&ast::Silence, String)> = Vec::new();
    let late: Vec<Error> = late
        .into_iter()
        .filter(|w| {
            if !w.has_place() {
                return true;
            }
            let (line, file) = (w.line(), w.at.file());
            for s in silences {
                if !s.alone && s.line == line && s.at.file() == file && s.ids.iter().any(|id| id == w.code) {
                    taken_back.push((s, w.code.to_string()));
                    return false;
                }
            }
            true
        })
        .collect();
    let mut out: Vec<Error> = warnings
        .into_iter()
        .filter(|w| {
            !(w.code == "W-SILENCE-UNUSED"
                && taken_back.iter().any(|(s, id)| {
                    w.at.file() == s.at.file() && w.line() == s.line && w.message.contains(&format!("`{id}`"))
                }))
        })
        .collect();
    out.extend(late);
    out
}

/// The warning for an id of a `// silence:` comment that silenced nothing on its line.
fn unused(id: &str, at: proc_macro2::Span) -> Error {
    if WARNINGS.iter().any(|(w, _)| *w == id) {
        return Error::new(
            "W-SILENCE-UNUSED",
            at,
            format!("`{id}` is not given on this line, so silencing it here does nothing"),
        )
        .with_help(format!("take `{id}` out of the comment, or move the comment to the line the warning points at"));
    }
    let e = Error::new("W-SILENCE-UNUSED", at, format!("`{id}` is not a warning the compiler gives"));
    if id.starts_with("E-") {
        return e.with_because("an error cannot be silenced: a program with one does not build");
    }
    let near = WARNINGS
        .iter()
        .map(|(w, _)| (super::unused::distance(&id.to_uppercase(), w), *w))
        .min()
        .filter(|(d, w)| *d <= w.len() / 3);
    match near {
        Some((_, w)) => e.with_help(format!("did you mean `{w}`?")),
        None => e.with_help("the warnings are listed in the book, When a program does not build"),
    }
}
