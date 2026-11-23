//! The libraries a notebook can include, and their books (`/api/libraries`, `/api/docs`).
//!
//! The list is `crate::FILES` (the files the page has, each by its name) and the library
//! every program has; each with the one line its `//!` doc comment begins with. A file's
//! book is `graph_compiler::book::docs::file_docs`: its overview, and each name with its
//! statements, its doc comment and its documented fields, as JSON.

use graph_compiler::book::docs::{self, DocEntry, FileDocs};
use serde_json::{json, Value};

/// The name the built-in library is asked for by (it is no file a program includes).
pub const BUILT_IN: &str = "library";

/// Every library the page has: the built-in one first, then each file of `FILES`.
pub fn libraries() -> Value {
    let mut out = vec![json!({
        "name": BUILT_IN,
        "title": "The library",
        "about": about(graph_compiler::book::library::LIBRARY_SOURCE),
        "built_in": true,
        "include": Value::Null,
    })];
    // the files that are libraries (`examples::LIBRARIES`), not the parts of examples
    for (path, text) in crate::FILES {
        let name = crate::file_name(path);
        if !crate::examples::LIBRARIES.contains(&name) {
            continue;
        }
        out.push(json!({
            "name": name,
            "title": name,
            "path": path,
            "about": about(text),
            "built_in": false,
            "include": format!("include \"{name}\";"),
            "names": docs::file_docs(text).map(|d| d.entries.len()).unwrap_or(0),
        }));
    }
    json!({ "libraries": out })
}

/// The first paragraph of a file's `//!` doc comment, on one line ("" when it has none).
pub fn about(text: &str) -> String {
    docs::file_docs(text)
        .ok()
        .and_then(|d| d.overview)
        .map(|o| docs::summary(&o))
        .unwrap_or_default()
}

/// The text of a library by its name: the built-in one, or a file of `FILES`.
pub fn library_text(name: &str) -> Option<&'static str> {
    if name == BUILT_IN {
        return Some(graph_compiler::book::library::LIBRARY_SOURCE);
    }
    crate::FILES
        .iter()
        .find(|(path, _)| crate::file_name(path) == name || *path == name)
        .map(|(_, t)| *t)
}

/// The book of a file's text, as JSON: `{ file, overview, entries: [{ name, kind, line,
/// definition, doc, summary, fields: [...] }] }`, or `{ error }` when it does not read.
pub fn book_json(file: &str, text: &str) -> Value {
    match docs::file_docs(text) {
        Ok(d) => book(file, &d),
        Err(e) => json!({ "file": file, "error": e }),
    }
}

fn book(file: &str, d: &FileDocs) -> Value {
    fn entry(e: &DocEntry) -> Value {
        json!({
            "name": e.name, "kind": e.kind, "line": e.line, "definition": e.definition,
            "doc": e.doc, "summary": e.doc.as_deref().map(docs::summary),
            "fields": e.fields.iter().map(entry).collect::<Vec<_>>(),
        })
    }
    json!({
        "file": file,
        "overview": d.overview,
        "entries": d.entries.iter().map(entry).collect::<Vec<_>>(),
    })
}

/// The doc comment of a name written at line `line` (0-based) and column `col` (characters)
/// of a text: the `///` lines above, when the name is the first thing on its line (a field
/// written after others on one line has none of its own).
pub fn doc_at(text: &str, line: usize, col: usize) -> Option<String> {
    let l = text.lines().nth(line)?;
    if !l.chars().take(col).all(char::is_whitespace) {
        return None;
    }
    doc_above(text, line)
}

/// The `///` lines just above line `line` (0-based) of a text, without their `///`: the doc
/// comment of what is written on that line. `None` when there are none.
pub fn doc_above(text: &str, line: usize) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut k = line.min(lines.len());
    let mut out = Vec::new();
    while k > 0 {
        let t = lines[k - 1].trim_start();
        match t.strip_prefix("///") {
            Some(rest) if !rest.starts_with('/') => {
                out.push(rest.strip_prefix(' ').unwrap_or(rest));
                k -= 1;
            }
            _ => break,
        }
    }
    if out.is_empty() {
        return None;
    }
    out.reverse();
    Some(out.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_above_a_line() {
        let t = "x: 1;\n/// one\n///  two\nSq: { side: Int32,\n  /// the area\n  area: 1 };";
        assert_eq!(doc_above(t, 3).as_deref(), Some("one\n two"));
        assert_eq!(doc_above(t, 5).as_deref(), Some("the area"));
        assert_eq!(doc_above(t, 0), None);
        assert_eq!(doc_above("//// not\nx: 1;", 1), None);
    }
}
