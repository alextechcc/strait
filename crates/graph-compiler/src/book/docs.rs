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

/// A definition laid out to be read: each statement on lines of its own, the fields of the
/// struct it defines one to a line, and any other braces, brackets or `match` arms broken
/// over lines, indented, when they do not fit in `width` characters. Only whitespace
/// changes: what is written stays as written, but comments are left out (a field's doc
/// comment is shown beside it by the Docs pane).
pub fn layout(src: &str, width: usize) -> String {
    let toks = lay_tokens(src);
    let mut out = Vec::new();
    let mut pos = 0;
    while pos < toks.len() {
        let parts = lay_parse(&toks, &mut pos, None);
        if parts.is_empty() {
            pos += 1;
            continue;
        }
        let mut line = String::new();
        lay_render(&parts, 0, 0, width, true, &mut line);
        // the `;` the statement ended with
        if toks.get(pos) == Some(&Tok::Semi) {
            line.push(';');
            pos += 1;
        }
        out.push(line);
    }
    out.join("\n")
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Open(char),
    Close(char),
    Comma,
    Semi,
    Space,
    Text(String),
}

fn lay_tokens(src: &str) -> Vec<Tok> {
    let cs: Vec<char> = src.chars().collect();
    let mut out: Vec<Tok> = Vec::new();
    let mut depth = 0usize;
    let mut i = 0;
    let push_text = |out: &mut Vec<Tok>, t: String| match out.last_mut() {
        Some(Tok::Text(x)) => x.push_str(&t),
        _ => out.push(Tok::Text(t)),
    };
    while i < cs.len() {
        let c = cs[i];
        if c == '/' && cs.get(i + 1) == Some(&'/') {
            while i < cs.len() && cs[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c.is_whitespace() {
            if out.last() != Some(&Tok::Space) {
                out.push(Tok::Space);
            }
            i += 1;
            continue;
        }
        if c == '"' {
            // a text, a regex (`r"…"`) or a text with holes (`f"…"`, whose holes may hold texts)
            let fmt = matches!(out.last(), Some(Tok::Text(t)) if t.ends_with('f'));
            let start = i;
            i += 1;
            let mut hole = 0usize;
            while i < cs.len() {
                match cs[i] {
                    '\\' => i += 1,
                    '{' if fmt && cs.get(i + 1) == Some(&'{') && hole == 0 => i += 1,
                    '{' if fmt => hole += 1,
                    '}' if fmt && hole > 0 => hole -= 1,
                    '"' if hole > 0 => {
                        i += 1;
                        while i < cs.len() && cs[i] != '"' {
                            if cs[i] == '\\' {
                                i += 1;
                            }
                            i += 1;
                        }
                    }
                    '"' => break,
                    _ => {}
                }
                i += 1;
            }
            let end = (i + 1).min(cs.len());
            push_text(&mut out, cs[start..end].iter().collect());
            i = end;
            continue;
        }
        match c {
            '{' | '[' | '(' => {
                depth += 1;
                out.push(Tok::Open(c));
            }
            '}' | ']' | ')' => {
                depth = depth.saturating_sub(1);
                out.push(Tok::Close(c));
            }
            ',' if depth > 0 => out.push(Tok::Comma),
            ';' if depth == 0 => out.push(Tok::Semi),
            _ => push_text(&mut out, c.to_string()),
        }
        i += 1;
    }
    out
}

#[derive(Clone, Debug)]
enum Lay {
    Text(String),
    Group { open: char, close: char, items: Vec<Vec<Lay>> },
}

/// The parts up to `close` (or, at the top, the end of the statement); the commas of a
/// group part its items.
fn lay_parse(toks: &[Tok], pos: &mut usize, close: Option<char>) -> Vec<Lay> {
    let mut items: Vec<Vec<Lay>> = vec![vec![]];
    while *pos < toks.len() {
        match &toks[*pos] {
            Tok::Semi if close.is_none() => break,
            Tok::Close(c) if close.is_some() => {
                let _ = c;
                *pos += 1;
                break;
            }
            Tok::Open(o) => {
                let cl = match o {
                    '{' => '}',
                    '[' => ']',
                    _ => ')',
                };
                *pos += 1;
                let inner = lay_parse_items(toks, pos, cl);
                items.last_mut().unwrap().push(Lay::Group { open: *o, close: cl, items: inner });
                continue;
            }
            Tok::Comma => items.push(vec![]),
            Tok::Space => items.last_mut().unwrap().push(Lay::Text(" ".into())),
            Tok::Text(t) => items.last_mut().unwrap().push(Lay::Text(t.clone())),
            Tok::Semi | Tok::Close(_) => items.last_mut().unwrap().push(Lay::Text(match &toks[*pos] {
                Tok::Semi => ";".into(),
                Tok::Close(c) => c.to_string(),
                _ => String::new(),
            })),
        }
        *pos += 1;
    }
    let mut first = items.into_iter().next().unwrap_or_default();
    lay_trim(&mut first);
    first
}

fn lay_parse_items(toks: &[Tok], pos: &mut usize, close: char) -> Vec<Vec<Lay>> {
    let mut items: Vec<Vec<Lay>> = vec![vec![]];
    while *pos < toks.len() {
        match &toks[*pos] {
            Tok::Close(_) => {
                *pos += 1;
                break;
            }
            Tok::Open(o) => {
                let cl = match o {
                    '{' => '}',
                    '[' => ']',
                    _ => ')',
                };
                *pos += 1;
                let inner = lay_parse_items(toks, pos, cl);
                items.last_mut().unwrap().push(Lay::Group { open: *o, close: cl, items: inner });
                continue;
            }
            Tok::Comma => items.push(vec![]),
            Tok::Space => items.last_mut().unwrap().push(Lay::Text(" ".into())),
            Tok::Text(t) => items.last_mut().unwrap().push(Lay::Text(t.clone())),
            Tok::Semi => items.last_mut().unwrap().push(Lay::Text(";".into())),
        }
        *pos += 1;
    }
    let _ = close;
    for it in &mut items {
        lay_trim(it);
    }
    items.retain(|it| !it.is_empty());
    items
}

/// Without the spaces at either end, and with one space where several were.
fn lay_trim(parts: &mut Vec<Lay>) {
    let mut out: Vec<Lay> = Vec::new();
    for p in parts.drain(..) {
        match (&p, out.last_mut()) {
            (Lay::Text(t), Some(Lay::Text(last))) => last.push_str(t),
            _ => out.push(p),
        }
    }
    for p in &mut out {
        if let Lay::Text(t) = p {
            while t.contains("  ") {
                *t = t.replace("  ", " ");
            }
        }
    }
    if let Some(Lay::Text(t)) = out.first_mut() {
        *t = t.trim_start().to_string();
    }
    if let Some(Lay::Text(t)) = out.last_mut() {
        *t = t.trim_end().to_string();
    }
    out.retain(|p| !matches!(p, Lay::Text(t) if t.is_empty()));
    *parts = out;
}

fn lay_flat(parts: &[Lay]) -> String {
    parts
        .iter()
        .map(|p| match p {
            Lay::Text(t) => t.clone(),
            Lay::Group { open, close, items } => {
                let inner: Vec<String> = items.iter().map(|it| lay_flat(it)).collect();
                if inner.is_empty() {
                    format!("{open}{close}")
                } else if *open == '{' {
                    format!("{{ {} }}", inner.join(", "))
                } else {
                    format!("{open}{}{close}", inner.join(", "))
                }
            }
        })
        .collect()
}

/// Writes `parts` at column `col` of a line indented `indent` levels. `top`: the parts of a
/// statement, whose own struct puts each field on a line.
fn lay_render(parts: &[Lay], indent: usize, col: usize, width: usize, top: bool, out: &mut String) {
    let pad = |n: usize| "    ".repeat(n);
    let mut col = col;
    for p in parts {
        match p {
            Lay::Text(t) => {
                out.push_str(t);
                col += t.chars().count();
            }
            Lay::Group { open, close, items } => {
                let flat = lay_flat(std::slice::from_ref(p));
                let fits = col + flat.chars().count() <= width;
                let own = top && *open == '{' && items.len() > 1;
                if items.is_empty() || *open == '(' || (fits && !own) {
                    if *open == '(' && !fits {
                        // parentheses stay on the line; what is in them may break
                        out.push('(');
                        col += 1;
                        for (k, it) in items.iter().enumerate() {
                            if k > 0 {
                                out.push_str(", ");
                                col += 2;
                            }
                            lay_render(it, indent, col, width, false, out);
                            col = out.rsplit('\n').next().map_or(0, |l| l.chars().count());
                        }
                        out.push(')');
                        col += 1;
                    } else {
                        out.push_str(&flat);
                        col += flat.chars().count();
                    }
                    continue;
                }
                out.push(*open);
                out.push('\n');
                for it in items {
                    out.push_str(&pad(indent + 1));
                    lay_render(it, indent + 1, (indent + 1) * 4, width, false, out);
                    out.push_str(",\n");
                }
                out.push_str(&pad(indent));
                out.push(*close);
                col = indent * 4 + 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_and_its_names() {
        let d = file_docs(
            "//! Shapes.\n//!\n//! ```\n//! sq.area\n//! ```\n\n/// A square.\nSq: { side: Int32,\n  /// side times side\n  area: side * side };\nsq: Sq: { side: 2 };\n/// once more\nsq: Sq;\ntag Unit;\n",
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
        assert_eq!(d.entries[2].kind, "tag");
        assert_eq!(summary("Line one\nline two.\n\nMore."), "Line one line two.");
    }

    #[test]
    fn a_definition_laid_out() {
        let t = "Template: { text: Str, with: List,\n    value: (format: { text, with }).value,\n    display: value };";
        assert_eq!(
            layout(t, 72),
            "Template: {\n    text: Str,\n    with: List,\n    value: (format: { text, with }).value,\n    display: value,\n};"
        );
        // short ones stay on their line; comments are left out
        assert_eq!(layout("Nat: Int: >= 0;  // the naturals", 72), "Nat: Int: >= 0;");
        assert_eq!(layout("Add: Numeric | { add: Operator };", 72), "Add: Numeric | { add: Operator };");
        // a `match` too long for its line puts each arm on one
        let m = "same: { a: _, b: _, value: match [a, b] { [_: Numeric, _: Numeric] => a == b, [_: Str, _: Str] => a == b, other => false } };";
        let l = layout(m, 72);
        assert!(l.contains("    value: match [a, b] {\n        [_: Numeric, _: Numeric] => a == b,\n"), "{l}");
        // texts, regexes and texts with holes are kept whole
        let f = "j: { p: Str, t: f\"{p}{(join: { parts: [\"a, b\"], by: \";\" }).text}\" };";
        assert!(layout(f, 72).contains("t: f\"{p}{(join: { parts: [\"a, b\"], by: \";\" }).text}\","), "{}", layout(f, 72));
        // two statements about one name, each on lines of its own
        assert_eq!(layout("x: Int32;\nx: 3;", 72), "x: Int32;\nx: 3;");
        assert_eq!(layout("Steps: [Step; _];", 72), "Steps: [Step; _];");
    }
}
