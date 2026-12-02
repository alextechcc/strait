//! `// silence: W-…` (book: When a program does not build, "Silencing a warning"): a comment
//! at the end of a line that names warnings the compiler is not to give for that line. It is
//! the one comment that means something to the compiler. The Rust tokenizer drops comments,
//! so they are read from the text: what is left of a line after its last token is only
//! white space and comments.

use super::ast::Silence;
use proc_macro2::{TokenStream, TokenTree};

/// The `// silence:` comments of a program's text `src`, whose tokens are `ts`, on the lines
/// from its first token to its last (`ts` may be part of the text: the inside of a `graph!`
/// in a Rust file). Inside `graph!` there are none: the tokens there carry no lines of their
/// own.
pub fn silences(src: &str, ts: &TokenStream) -> Vec<Silence> {
    if crate::in_macro() {
        return Vec::new();
    }
    // (a text that says `silence:` nowhere has none: where each token ends is not looked up,
    // which costs more the longer the text is)
    if !src.contains("silence:") {
        return Vec::new();
    }
    // (only a line with `//` and `silence:` after it can say one: where the tokens around such
    // a line end is looked up for it alone, by halves over the tokens in order, rather than
    // for every token, which costs a long text more than reading it)
    let lines: Vec<&str> = src.lines().collect();
    let candidates: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, t)| t.find("//").is_some_and(|a| t[a..].contains("silence:")))
        .map(|(i, _)| i + 1)
        .collect();
    if candidates.is_empty() {
        return Vec::new();
    }
    // every token that is not a group, and each group's brackets, in the order of the text:
    // none overlaps another, so each starts after the one before ends. (A group is kept as
    // its brackets unless one of those lines is from its `(` to the line before its `)`: what
    // is inside it starts after the `(` and ends before the `)`, so it is the last token
    // starting on or before a line only when the `)` is on a later line.)
    let mut toks = Vec::new();
    leaves(ts, &candidates, &mut toks);
    let (Some(first), Some(last)) = (toks.first(), toks.last()) else {
        return Vec::new();
    };
    let (first, last) = (first.start().line, last.end().line);
    let mut out = Vec::new();
    for line in candidates {
        if line < first || line > last {
            continue;
        }
        // the last token that starts on this line or before: it is the one that ends last on
        // the line, if any does, and the only one that may run on past it
        let i = toks.partition_point(|t| t.start().line <= line);
        let Some(before) = i.checked_sub(1).map(|k| toks[k]) else { continue };
        let end = before.end();
        if end.line > line {
            continue;
        }
        let on_line = (end.line == line).then_some((end.column, before));
        let text = lines[line - 1];
        let from = on_line.map_or(0, |(c, _)| c);
        let rest: String = text.chars().skip(from).collect();
        let Some(at) = rest.find("//") else { continue };
        let comment = &rest[at + 2..];
        // `///` and `//!` are doc comments (tokens already, never here)
        if comment.starts_with('/') || comment.starts_with('!') {
            continue;
        }
        let Some(names) = comment.trim_start().strip_prefix("silence:") else { continue };
        let (alone, span) = match on_line {
            Some((_, s)) => (false, s),
            // a line of its own: the next token is the place told of it (or, at the end of the
            // text, the last)
            None => (true, toks.get(i).copied().unwrap_or(toks[toks.len() - 1])),
        };
        out.push(Silence { ids: ids(names), line, at: span, alone });
    }
    out
}

/// The ids a `// silence:` comment names: words parted by commas. Anything after the last
/// id and a space is a note for the reader (`// silence: W-KEEPS-ALL the log is the point`).
fn ids(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    loop {
        rest = rest.trim_start();
        let end = rest.find(|c: char| c.is_whitespace() || c == ',').unwrap_or(rest.len());
        if end > 0 {
            out.push(rest[..end].to_string());
        }
        rest = rest[end..].trim_start();
        match rest.strip_prefix(',') {
            Some(r) => rest = r,
            None => break,
        }
    }
    out
}

/// Every token that is not a group (and each group's brackets), in the order of the text,
/// looking inside only the groups that open on or before one of the `lines` and close after
/// it.
fn leaves(ts: &TokenStream, lines: &[usize], out: &mut Vec<proc_macro2::Span>) {
    for t in ts.clone() {
        match t {
            TokenTree::Group(g) => {
                let (open, close) = (g.span_open(), g.span_close());
                out.push(open);
                let (from, to) = (open.start().line, close.start().line);
                if lines.iter().any(|&l| from <= l && l < to) {
                    leaves(&g.stream(), lines, out);
                }
                out.push(close);
            }
            other => out.push(other.span()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(src: &str) -> Vec<(usize, Vec<String>, bool)> {
        let ts: TokenStream = src.parse().unwrap();
        silences(src, &ts).into_iter().map(|s| (s.line, s.ids, s.alone)).collect()
    }

    #[test]
    fn a_comment_at_the_end_of_a_line() {
        let src = "a: 1;\nb: [n for n in xs],    // silence: W-KEEPS-ALL\nc: 2; // a plain comment\n";
        assert_eq!(of(src), vec![(2, vec!["W-KEEPS-ALL".to_string()], false)]);
    }

    #[test]
    fn several_ids_and_a_note() {
        let src = "a: 1; // silence: W-UNUSED, W-PATTERN-READS the note\n";
        assert_eq!(of(src), vec![(1, vec!["W-UNUSED".into(), "W-PATTERN-READS".into()], false)]);
    }

    #[test]
    fn not_in_a_text_nor_a_doc_comment() {
        let src = "a: \"// silence: W-UNUSED\";\n/// silence: W-UNUSED\nb: \"x\n// silence: W-UNUSED\n\";\n";
        assert_eq!(of(src), vec![]);
    }

    #[test]
    fn a_line_of_its_own() {
        let src = "a: 1;\n// silence: W-UNUSED\nb: 2;\n";
        assert_eq!(of(src), vec![(2, vec!["W-UNUSED".to_string()], true)]);
    }

    #[test]
    fn naming_nothing() {
        assert_eq!(of("a: 1; // silence:\n"), vec![(1, vec![], false)]);
    }

    /// Every token that is not a group (and each group's brackets), in the order of the text.
    fn leaves_all(ts: &TokenStream, out: &mut Vec<proc_macro2::Span>) {
        for t in ts.clone() {
            match t {
                TokenTree::Group(g) => {
                    out.push(g.span_open());
                    leaves_all(&g.stream(), out);
                    out.push(g.span_close());
                }
                other => out.push(other.span()),
            }
        }
    }

    /// The comments found by looking at every token's lines, as this file did before it
    /// looked up only the lines that may say one.
    fn by_every_token(src: &str, ts: &TokenStream) -> Vec<(usize, Vec<String>, bool, proc_macro2::LineColumn)> {
        let mut spans = Vec::new();
        leaves_all(ts, &mut spans);
        let toks: Vec<_> = spans.iter().map(|s| (*s, s.start(), s.end())).collect();
        if toks.is_empty() {
            return Vec::new();
        }
        let lines: Vec<&str> = src.lines().collect();
        let mut ends: Vec<Option<(usize, proc_macro2::Span)>> = vec![None; lines.len() + 1];
        let mut runs_on = vec![false; lines.len() + 1];
        for &(span, start, end) in &toks {
            for l in start.line..end.line {
                if let Some(r) = runs_on.get_mut(l) {
                    *r = true;
                }
            }
            if let Some(e) = ends.get_mut(end.line) {
                if e.is_none_or(|(c, _)| end.column >= c) {
                    *e = Some((end.column, span));
                }
            }
        }
        let first = toks.iter().map(|t| t.1.line).min().unwrap_or(1);
        let last = toks.iter().map(|t| t.2.line).max().unwrap_or(0);
        let mut out = Vec::new();
        for (i, text) in lines.iter().enumerate() {
            let line = i + 1;
            if runs_on[line] || line < first || line > last {
                continue;
            }
            let from = ends[line].map_or(0, |(c, _)| c);
            let rest: String = text.chars().skip(from).collect();
            let Some(at) = rest.find("//") else { continue };
            let comment = &rest[at + 2..];
            if comment.starts_with('/') || comment.starts_with('!') {
                continue;
            }
            let Some(names) = comment.trim_start().strip_prefix("silence:") else { continue };
            let (alone, span) = match ends[line] {
                Some((_, s)) => (false, s),
                None => {
                    let next = toks.iter().find(|(_, s, _)| s.line > line);
                    (true, next.unwrap_or(toks.last().unwrap()).0)
                }
            };
            out.push((line, ids(names), alone, span.start()));
        }
        out
    }

    /// Every `.graph` file of the repository (the library's among them) and some made-up
    /// texts: the lines looked up alone say what every token's lines say.
    #[test]
    fn the_lines_looked_up_alone_say_what_every_token_says() {
        fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            let Ok(rd) = std::fs::read_dir(dir) else { return };
            for e in rd.flatten() {
                let p = e.path();
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if name.starts_with('.') || name == "target" || name == "node_modules" {
                    continue;
                }
                if p.is_dir() {
                    files(&p, out);
                } else if p.extension().is_some_and(|x| x == "graph") {
                    out.push(p);
                }
            }
        }
        let mut paths = Vec::new();
        files(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."), &mut paths);
        let mut texts: Vec<String> = paths.iter().filter_map(|p| std::fs::read_to_string(p).ok()).collect();
        texts.push("a: \"x\n// silence: W-A\n\"; // silence: W-B\n// silence: W-C\n".into());
        texts.push("// silence: W-A\na: 1;\nb: { c: 2, // silence: W-B\n};\n// silence: W-C\n".into());
        texts.push("a: f\"{x}\n// silence: W-A\";\nb: \"http://x\" // silence: W-B\n".into());
        texts.push("a: [1, \"// silence: W-A\"]; // silence: W-B\nb: [\n1, // silence: W-C\n[2, // silence: W-D\n3]]; c: { d: \"x\n// silence: W-E\ny\" } // silence: W-F\n".into());
        let mut said = 0;
        for src in &texts {
            let Ok(ts) = src.parse::<TokenStream>() else { continue };
            let mine: Vec<_> = silences(src, &ts).into_iter().map(|s| (s.line, s.ids, s.alone, s.at.start())).collect();
            assert_eq!(mine, by_every_token(src, &ts), "in:\n{src}");
            said += mine.len();
        }
        assert!(said > 0);
    }
}
