//! The book of a file, from its doc comments (the book, `book/src/getting-started/doc-comments.md`): what
//! its `//!` lines say about the whole file, and, for each name it defines, the statement as
//! written with the `///` lines before it and those of its fields. The web REPL's Docs view
//! reads it; nothing here changes what a program means.
//!
//! Doc text is Markdown. A fenced code block in it is an example, shown as written: it is
//! not run (running doc examples as tests is future work, book: "Not built yet").

use graph_syntax::book as ast;

/// The book of one file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileDocs {
    /// The `//!` lines.
    pub overview: Option<String>,
    /// Every name the file defines, in the order written (several statements about one name
    /// are one entry, their docs one after another).
    pub entries: Vec<DocEntry>,
}

/// One name of a file, or one field of a name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DocEntry {
    pub name: String,
    /// `id` for `Name: id;`, else `name`, or `field` for a field.
    pub kind: &'static str,
    /// The first line (1-based) of its first statement.
    pub line: usize,
    /// Its statements as written (for a field, its line or lines in the braces).
    pub definition: String,
    /// The `///` lines before it.
    pub doc: Option<String>,
    /// The fields written in its braces that have a doc comment, or any field when the
    /// struct is documented.
    pub fields: Vec<DocEntry>,
}

/// The book of a file's text. An error when it does not read.
pub fn file_docs(src: &str) -> Result<FileDocs, String> {
    let program = ast::parse_program_str(src).map_err(|e| e.message.clone())?;
    let lines: Vec<&str> = src.lines().collect();
    let text = |first: usize, last: usize| -> String {
        let last = last.min(lines.len());
        if first == 0 || first > last {
            return String::new();
        }
        lines[first - 1..last].join("\n")
    };
    let mut entries: Vec<DocEntry> = Vec::new();
    for it in &program.items {
        let (name, kind, span, doc, fields) = match it {
            ast::Item::Statement(st) => {
                let Some(n) = st.left.as_name() else { continue };
                let kind = if st.tag_name().is_some() { "id" } else { "name" };
                (n.name.clone(), kind, st.span, st.doc.clone(), field_docs(&st.right, &text, st.doc.is_some()))
            }
            _ => continue,
        };
        let (first, last) = (span.start().line, span.end().line);
        let written = text(first, last);
        match entries.iter_mut().find(|e| e.name == name) {
            Some(e) => {
                e.definition.push('\n');
                e.definition.push_str(&written);
                if let Some(d) = doc {
                    e.doc = Some(match e.doc.take() {
                        Some(old) => format!("{old}\n\n{d}"),
                        None => d,
                    });
                }
                e.fields.extend(fields);
            }
            None => entries.push(DocEntry {
                name: name.to_string(),
                kind,
                line: first,
                definition: written,
                doc,
                fields,
            }),
        }
    }
    Ok(FileDocs {
        overview: program.doc,
        entries,
    })
}

/// The fields of a struct written on the right of a statement (also beside `:` or `|`) that
/// have a doc comment; every field when `all`.
fn field_docs(e: &ast::Expr, text: &dyn Fn(usize, usize) -> String, all: bool) -> Vec<DocEntry> {
    let mut out = Vec::new();
    match &e.kind {
        ast::ExprKind::Struct { entries } => {
            for en in entries {
                let ast::Entry::Statement(st) = en else { continue };
                let Some(n) = st.left.as_name() else { continue };
                if st.doc.is_none() && !all {
                    continue;
                }
                let (first, last) = (st.span.start().line, st.span.end().line);
                // a field on a line with others is shown as its own statement
                let written = if first == last {
                    let line = text(first, first);
                    let (a, b) = (st.span.start().column, st.span.end().column);
                    let cs: Vec<char> = line.chars().collect();
                    if a < b && b <= cs.len() {
                        cs[a..b].iter().collect()
                    } else {
                        st.to_string()
                    }
                } else {
                    text(first, last).trim().to_string()
                };
                out.push(DocEntry {
                    name: n.name.to_string(),
                    kind: "field",
                    line: first,
                    definition: written.trim_end_matches(',').to_string(),
                    doc: st.doc.clone(),
                    fields: vec![],
                });
            }
        }
        ast::ExprKind::Binary { left, right, .. } => {
            out.extend(field_docs(left, text, all));
            out.extend(field_docs(right, text, all));
        }
        _ => {}
    }
    out
}

/// The first paragraph of a doc text, on one line: the summary a list shows.
pub fn summary(doc: &str) -> String {
    doc.split("\n\n")
        .map(str::trim)
        .find(|p| !p.is_empty() && !p.starts_with('#') && !p.starts_with("```"))
        .unwrap_or("")
        .lines()
        .map(str::trim)
        .collect::<Vec<_>>()
        .join(" ")
}

/// A definition laid out to be read, by the language's one layout (book: Style;
/// `graph_syntax::format`) at `width` characters: what fits stays on its line, a struct or a
/// `match` that does not has a field or an arm a line. Only whitespace changes, but comments
/// are left out (a field's doc comment is shown beside it by the Docs pane).
pub fn layout(src: &str, width: usize) -> String {
    graph_syntax::format::layout(src, width)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_and_its_names() {
        let d = file_docs(
            "//! Shapes.\n//!\n//! ```\n//! sq.area\n//! ```\n\n/// A square.\nSq: { side: Int32,\n  /// side times side\n  area: side * side };\nsq: Sq: { side: 2 };\n/// once more\nsq: Sq;\nUnit: id;\n",
        )
        .unwrap();
        assert_eq!(d.overview.as_deref(), Some("Shapes.\n\n```\nsq.area\n```"));
        assert_eq!(d.entries.len(), 3);
        let sq = &d.entries[0];
        assert_eq!((sq.name.as_str(), sq.doc.as_deref(), sq.line), ("Sq", Some("A square."), 8));
        assert_eq!(sq.fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["side", "area"]);
        assert_eq!(sq.fields[0].definition, "side: Int32");
        assert_eq!(sq.fields[1].doc.as_deref(), Some("side times side"));
        assert_eq!(d.entries[1].doc.as_deref(), Some("once more"));
        assert_eq!(d.entries[1].definition, "sq: Sq: { side: 2 };\nsq: Sq;");
        assert_eq!(d.entries[2].kind, "id");
        assert_eq!(summary("Line one\nline two.\n\nMore."), "Line one line two.");
    }

    #[test]
    fn a_definition_laid_out() {
        let t = "Template: { text: Str, with: List,\n    value: (format: { text, with }).value,\n    display: value };";
        assert_eq!(
            layout(t, 72),
            "Template: {\n    text:    Str,\n    with:    List,\n    value:   (format: { text, with }).value,\n    display: value,\n};"
        );
        // short ones stay on their line; comments are left out
        assert_eq!(layout("Nat: Int: >= 0;  // the naturals", 72), "Nat: Int: >= 0;");
        assert_eq!(layout("Addable: Number | { add: Operator };", 72), "Addable: Number | { add: Operator };");
        // a `match` too long for its line puts each arm on one
        let m = "same: { a: _, b: _, value: match [a, b] { [_: Number, _: Number] => a == b, [_: Str, _: Str] => a == b, other => false } };";
        let l = layout(m, 72);
        assert!(l.contains("    value: match [a, b] {\n        [_: Number, _: Number] => a == b,\n"), "{l}");
        // texts, regexes and texts with holes are kept whole
        let f = "j: { p: Str, t: f\"{p}{(join: { parts: [\"a, b\"], by: \";\" }).text}\" };";
        assert!(layout(f, 72).contains("t: f\"{p}{(join: { parts: [\"a, b\"], by: \";\" }).text}\""), "{}", layout(f, 72));
        // two statements about one name, each on lines of its own
        assert_eq!(layout("x: Int32;\nx: 3;", 72), "x: Int32;\nx: 3;");
        assert_eq!(layout("Steps: [Step; _];", 72), "Steps: [Step; _];");
    }
}
