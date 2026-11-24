//! The libraries a notebook can include, and their books (`/api/libraries`, `/api/docs`).
//!
//! The list is `crate::FILES` (the files the page has, each by its name) and the library
//! every program has; each with the one line its `//!` doc comment begins with. A file's
//! book is `graph_compiler::book::docs::file_docs`: its overview, and each name with its
//! statements (also laid out to be read: `pretty`), its doc comment and its documented
//! fields, as JSON.
//!
//! The outline (`/api/outline`, `outline_json`) is what the compiler says about every name the
//! notebook sees: the library's, the included files' and the notebook's own, each in its
//! group (a type, an interface, a tag, an operation or a value:
//! `graph_compiler::book::outline`), with what it narrows by and what narrows by it, what
//! uses it, the fields its values have (its operations) and the operators they give.

use graph_compiler::book::definition::File;
use graph_compiler::book::docs::{self, DocEntry, FileDocs};
use graph_compiler::book::library::{KIND_FIELDS, OPERATOR_FIELDS};
use graph_compiler::book::outline::{self as ol, Group, Role};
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
            "pretty": if e.kind == "field" { Value::Null } else { json!(docs::layout(&e.definition, 72)) },
            "pretty_narrow": if e.kind == "field" { Value::Null } else { json!(docs::layout(&e.definition, 40)) },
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

/// What `a op b` is written as for each operator field (section 9).
pub const OPERATOR_FORMS: &[(&str, &[&str])] = &[
    ("add", &["a + b"]),
    ("sub", &["a - b"]),
    ("mul", &["a * b"]),
    ("div", &["a / b"]),
    ("rem", &["a % b"]),
    ("neg", &["-a"]),
    ("eq", &["a == b", "a != b"]),
    ("cmp", &["a < b", "a <= b", "a > b", "a >= b"]),
];

/// The name of a file the Docs pane shows an item of: `library`, an included file's name
/// (`html.graph`), or `notebook`.
pub fn file_of(f: &File) -> String {
    match f {
        File::Library => BUILT_IN.to_string(),
        File::Program => "notebook".to_string(),
        File::Included(Some(m)) => format!("{m}.graph"),
        File::Included(None) => "included".to_string(),
    }
}

/// The Library pane's entry about a field every value of kind `kind` has: one about that
/// kind (`a text`) first, then one about any value.
fn field_entry(f: &str, kind: &str) -> Option<&'static crate::library::Entry> {
    let words = |e: &crate::library::Entry| e.name.split(|c: char| c == ',' || c.is_whitespace()).any(|w| w == f);
    let of_kind = format!("a {kind}");
    let es: Vec<&crate::library::Entry> = crate::library::ENTRIES.iter().filter(|e| words(e)).collect();
    es.iter()
        .find(|e| e.give.starts_with(&of_kind))
        .or_else(|| es.iter().find(|e| e.give == "any value"))
        .copied()
}

/// The first line of the first fenced example of a doc text.
fn first_example(doc: &str) -> Option<String> {
    let mut lines = doc.lines();
    lines.find(|l| l.trim_start().starts_with("```"))?;
    lines
        .take_while(|l| !l.trim_start().starts_with("```"))
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with("//"))
        .map(str::to_string)
}

/// The outline of a program, as JSON for the Docs pane: `{ items: [...] }`, or `{ error }`.
/// `cell_of` gives, for a line of the program, the cell (its id) and the line in it.
pub fn outline_json(src: &str, cell_of: &dyn Fn(usize) -> Option<(String, usize)>) -> Value {
    let o = match ol::outline(src, crate::files()) {
        Ok(o) => o,
        Err(e) => return json!({ "error": e }),
    };
    outline_value(&o, cell_of)
}

fn outline_value(o: &ol::Outline, cell_of: &dyn Fn(usize) -> Option<(String, usize)>) -> Value {
    let n = o.items.len();
    let mut narrowed_by = vec![vec![]; n];
    let mut copied_into = vec![vec![]; n];
    let mut part_of = vec![vec![]; n];
    let mut used_in = vec![vec![]; n];
    for (i, it) in o.items.iter().enumerate() {
        for j in &it.narrows {
            narrowed_by[*j].push(i);
        }
        for j in &it.copies {
            copied_into[*j].push(i);
        }
        for j in &it.unites {
            part_of[*j].push(i);
        }
        for j in &it.mentions {
            used_in[*j].push(i);
        }
    }
    let lib = |name: &str| o.find(name, &File::Library);
    let family = |f: &str| o.items.iter().position(|it| it.family_of.as_deref() == Some(f));
    // the types every value of a kind is in: those of the library of that kind that narrow
    // by nothing of it
    // (the sets of the language of that kind when there are any: `Str` for texts; else the
    // library's types of that kind that narrow nothing of it and are no part of another:
    // `Bool`, `List`)
    let roots = |kind: &str| -> Vec<usize> {
        let of_kind = |it: &ol::Item| it.file == File::Library && it.group == Group::Type && it.kind == Some(kind);
        let lang: Vec<usize> = o.items.iter().enumerate().filter(|(_, it)| of_kind(it) && it.line == 0).map(|(i, _)| i).collect();
        if !lang.is_empty() {
            return lang;
        }
        o.items
            .iter()
            .enumerate()
            .filter(|(i, it)| {
                of_kind(it)
                    && !it.narrows.iter().any(|j| o.items[*j].kind == Some(kind))
                    && !part_of[*i].iter().any(|j: &usize| o.items[*j].kind == Some(kind))
            })
            .map(|(i, _)| i)
            .collect()
    };
    let mut items = Vec::with_capacity(n);
    for (i, it) in o.items.iter().enumerate() {
        let file = file_of(&it.file);
        let (cell, cell_line) = match (&it.file, it.line) {
            (File::Program, l) if l > 0 => match cell_of(l) {
                Some((c, cl)) => (json!(c), json!(cl)),
                None => (Value::Null, Value::Null),
            },
            _ => (Value::Null, Value::Null),
        };
        let shows_fields = matches!(it.group, Group::Type | Group::Tag | Group::Value);
        // what its values have: the fields of their kind, then its own worked out
        let mut ops: Vec<Value> = Vec::new();
        let mut seen: Vec<String> = Vec::new();
        let kind = if shows_fields { it.kind } else { None };
        // the fields its own definition writes are shown there, each with its doc
        let own = |f: &str| it.fields.iter().any(|x| x.name == f && x.from == i);
        if let Some(k) = kind {
            let fs = KIND_FIELDS.iter().find(|(kk, _)| *kk == k).map(|(_, f)| *f).unwrap_or(&[]);
            for f in fs.iter().filter(|f| !ol::is_operator_field(f) && !own(f)) {
                // written in the library (a list's fields, in `Cons` and `Empty`)
                let written = if k == "list" {
                    ["Cons", "Empty"].iter().find_map(|h| {
                        let hi = lib(h)?;
                        o.items[hi].fields.iter().find(|x| x.name == *f && x.from == hi).map(|x| (hi, x.doc.clone()))
                    })
                } else {
                    None
                };
                let entry = field_entry(f, k);
                let doc = written.as_ref().and_then(|(_, d)| d.clone());
                let about = doc.as_deref().map(docs::summary).or_else(|| entry.map(|e| e.about.to_string()));
                let example = doc.as_deref().and_then(first_example).or_else(|| entry.map(|e| e.example.to_string()).filter(|x| !x.is_empty()));
                ops.push(json!({
                    "field": f, "about": about, "example": example,
                    "from": written.map(|(h, _)| h), "provided": doc.is_none(),
                }));
                seen.push(f.to_string());
            }
        }
        if shows_fields {
            for f in &it.fields {
                if ol::is_operator_field(&f.name) || seen.contains(&f.name) || f.from == i {
                    continue;
                }
                if !matches!(f.role, Role::WorkedOut | Role::Operation) {
                    continue;
                }
                let by: Vec<usize> = o
                    .items
                    .iter()
                    .enumerate()
                    .filter(|(_, op)| op.behind.iter().any(|(t, p)| *t == f.from && (p == &f.name || p.starts_with(&format!("{}.", f.name)))))
                    .map(|(j, _)| j)
                    .collect();
                ops.push(json!({
                    "field": f.name, "about": f.doc.as_deref().map(docs::summary),
                    "example": f.doc.as_deref().and_then(first_example),
                    "from": f.from, "by": by, "role": f.role.name(),
                }));
                seen.push(f.name.clone());
            }
        }
        // the operators its values give
        let mut operators: Vec<Value> = Vec::new();
        if shows_fields {
            for (f, forms) in OPERATOR_FORMS {
                let home = match kind {
                    Some(k) => OPERATOR_FIELDS
                        .iter()
                        .find(|(kk, _, fs)| *kk == k && fs.contains(f))
                        .and_then(|(_, h, _)| lib(h)),
                    None => None,
                };
                let written = it.fields.iter().find(|x| x.name == *f).map(|x| x.from);
                // a tag's `eq`: a tag is equal only to itself (section 4)
                let tag_eq = kind == Some("tag") && *f == "eq";
                if home.is_none() && written.is_none() && !tag_eq {
                    continue;
                }
                operators.push(json!({
                    "field": f, "forms": forms, "from": written.or(home), "family": family(f),
                    "provided": written.is_none() && home.is_none(),
                }));
            }
        }
        // what has it: for a struct of a kind's operator fields, the types of that kind; for
        // the family of an operator field, the types that give that field
        let mut has_it: Vec<usize> = Vec::new();
        for k in &it.operators_of {
            has_it.extend(roots(k));
        }
        if let Some(f) = &it.family_of {
            for (j, t) in o.items.iter().enumerate() {
                if t.group == Group::Type && j != i && t.fields.iter().any(|x| &x.name == f && x.from == j) {
                    has_it.push(j);
                }
            }
            for (k, _, fs) in OPERATOR_FIELDS {
                if fs.contains(&f.as_str()) {
                    has_it.extend(roots(k));
                }
            }
        }
        has_it.dedup();
        items.push(json!({
            "id": i, "name": it.name, "file": file, "line": it.line, "cell": cell, "cell_line": cell_line,
            "group": it.group.name(), "kind": it.kind, "about": it.about,
            "narrows": it.narrows, "copies": it.copies, "unites": it.unites, "mentions": it.mentions,
            "narrowed_by": narrowed_by[i], "copied_into": copied_into[i], "part_of": part_of[i], "used_in": used_in[i],
            "behind": it.behind.iter().map(|(t, p)| json!({ "item": t, "field": p })).collect::<Vec<_>>(),
            "has_it": has_it, "operators_of": it.operators_of, "family_of": it.family_of,
            "fields": it.fields.iter().map(|f| json!({ "name": f.name, "role": f.role.name(), "from": f.from })).collect::<Vec<_>>(),
            "operations": ops, "operators": operators,
        }));
    }
    json!({ "items": items })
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
