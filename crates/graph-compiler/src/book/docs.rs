//! The book of a file, from its doc comments (the book, `book/src/getting-started/doc-comments.md`): what
//! its `//!` lines say about the whole file, and, for each name it defines, the statement as
//! written with the `///` lines before it and those of its fields. The web REPL's Docs view
//! and `cargo graph test` (which runs the examples) read it; nothing here changes what a
//! program means.
//!
//! Doc text is Markdown. A fenced code block in it is an example: a few statements and
//! questions written as in a cell of a notebook that includes the file. A line
//! `question // => answer` asks `question` and expects the REPL's answer, `answer`
//! (`// => error E-CODE` expects an error with that code). A block whose info string is
//! `refused` must not build; `ignore` and any other language (`text`, `rust`) are not run.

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
    /// `tag` for `tag Name;`, else `name`, or `field` for a field.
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

/// An example of a doc comment: a fenced code block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Example {
    pub code: String,
    /// Its info string, lower case (`""`, `graph`, `refused`, `ignore`, `text`, …).
    pub info: String,
    /// The line (0-based) of the doc text its first line of code is on.
    pub at: usize,
}

impl Example {
    /// Whether `cargo graph test` runs it: no info string, `graph`, or `refused`.
    pub fn runs(&self) -> bool {
        matches!(self.info.as_str(), "" | "graph" | "newlang" | "refused")
    }
    /// Whether it must not build.
    pub fn refused(&self) -> bool {
        self.info == "refused"
    }
    /// Its checks: each line `question // => answer`, as (line in the example, question,
    /// answer).
    pub fn checks(&self) -> Vec<(usize, String, String)> {
        self.code
            .lines()
            .enumerate()
            .filter_map(|(k, l)| {
                let (q, a) = l.split_once("// =>")?;
                let q = q.trim();
                (!q.is_empty()).then(|| (k, q.to_string(), a.trim().to_string()))
            })
            .collect()
    }
    /// What it states: every line but its checks (their questions are asked, not stated).
    pub fn statements(&self) -> String {
        self.code
            .lines()
            .map(|l| if l.contains("// =>") { "" } else { l })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// The fenced code blocks of a Markdown text.
pub fn examples(doc: &str) -> Vec<Example> {
    let mut out = Vec::new();
    let lines: Vec<&str> = doc.lines().collect();
    let mut k = 0;
    while k < lines.len() {
        let t = lines[k].trim_start();
        let fence = if t.starts_with("```") {
            "```"
        } else if t.starts_with("~~~") {
            "~~~"
        } else {
            k += 1;
            continue;
        };
        let info = t[3..]
            .trim()
            .split(|c: char| c == ',' || c.is_whitespace())
            .next()
            .unwrap_or("")
            .to_lowercase();
        let at = k + 1;
        let mut body = Vec::new();
        k += 1;
        while k < lines.len() && !lines[k].trim_start().starts_with(fence) {
            body.push(lines[k]);
            k += 1;
        }
        k += 1;
        out.push(Example {
            code: body.join("\n"),
            info,
            at,
        });
    }
    out
}

/// The book of a file's text. An error when it does not read.
pub fn file_docs(src: &str) -> Result<FileDocs, String> {
    let program = ast::parse_program_str(src).map_err(|e| e.message)?;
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
                (n.name.clone(), "name", st.span, st.doc.clone(), field_docs(&st.right, &text, st.doc.is_some()))
            }
            ast::Item::Tag(t) => (t.name.name.clone(), "tag", t.span, t.doc.clone(), vec![]),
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
                name,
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

/// The fields of a struct written on the right of a statement (also beside `&` or `|`) that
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
                    name: n.name.clone(),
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

/// Every example of a file's docs, with where it is from: the file's overview (`None`) or a
/// name (and field, `name.field`).
pub fn all_examples(d: &FileDocs) -> Vec<(Option<String>, Example)> {
    let mut out: Vec<(Option<String>, Example)> = Vec::new();
    if let Some(o) = &d.overview {
        out.extend(examples(o).into_iter().map(|x| (None, x)));
    }
    for e in &d.entries {
        if let Some(doc) = &e.doc {
            out.extend(examples(doc).into_iter().map(|x| (Some(e.name.clone()), x)));
        }
        for f in &e.fields {
            if let Some(doc) = &f.doc {
                out.extend(
                    examples(doc)
                        .into_iter()
                        .map(|x| (Some(format!("{}.{}", e.name, f.name)), x)),
                );
            }
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_and_its_names() {
        let d = file_docs(
            "//! Shapes.\n//!\n//! ```\n//! sq.area // => 4\n//! ```\n\n/// A square.\nSq: { side: Int32,\n  /// side times side\n  area: side * side };\nsq: Sq & { side: 2 };\n/// once more\nsq: Sq;\ntag Unit;\n",
        )
        .unwrap();
        assert_eq!(d.overview.as_deref(), Some("Shapes.\n\n```\nsq.area // => 4\n```"));
        assert_eq!(d.entries.len(), 3);
        let sq = &d.entries[0];
        assert_eq!((sq.name.as_str(), sq.doc.as_deref(), sq.line), ("Sq", Some("A square."), 8));
        assert_eq!(sq.fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["side", "area"]);
        assert_eq!(sq.fields[0].definition, "side: Int32");
        assert_eq!(sq.fields[1].doc.as_deref(), Some("side times side"));
        assert_eq!(d.entries[1].doc.as_deref(), Some("once more"));
        assert_eq!(d.entries[1].definition, "sq: Sq & { side: 2 };\nsq: Sq;");
        assert_eq!(d.entries[2].kind, "tag");
        let ex = all_examples(&d);
        assert_eq!(ex.len(), 1);
        assert_eq!(ex[0].1.checks(), vec![(0, "sq.area".into(), "4".into())]);
        assert_eq!(summary("Line one\nline two.\n\nMore."), "Line one line two.");
    }

    #[test]
    fn info_strings() {
        let xs = examples("a\n```refused\nx: 1 & 2;\n```\n```text\nnot code\n```\n~~~\ny: 1;\n~~~");
        assert_eq!(xs.iter().map(|x| (x.info.as_str(), x.runs())).collect::<Vec<_>>(), [("refused", true), ("text", false), ("", true)]);
        assert!(xs[0].refused());
        assert_eq!(xs[2].at, 8);
    }
}
