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
    let mut toks = Vec::new();
    leaves(ts, &mut toks);
    if toks.is_empty() {
        return Vec::new();
    }
    // for each line: the column the last token on it ends at, and that token; whether a token
    // (a text written over several lines) runs on past its end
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
        // `///` and `//!` are doc comments (tokens already, never here)
        if comment.starts_with('/') || comment.starts_with('!') {
            continue;
        }
        let Some(names) = comment.trim_start().strip_prefix("silence:") else { continue };
        let (alone, span) = match ends[line] {
            Some((_, s)) => (false, s),
            // a line of its own: the next token is the place told of it (or, at the end of the
            // text, the last)
            None => {
                let next = toks.iter().find(|(_, s, _)| s.line > line);
                (true, next.unwrap_or(toks.last().unwrap()).0)
            }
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

/// Every token that is not a group (and each group's brackets), with where it starts and ends.
fn leaves(
    ts: &TokenStream,
    out: &mut Vec<(proc_macro2::Span, proc_macro2::LineColumn, proc_macro2::LineColumn)>,
) {
    for t in ts.clone() {
        match t {
            TokenTree::Group(g) => {
                let (o, c) = (g.span_open(), g.span_close());
                out.push((o, o.start(), o.end()));
                leaves(&g.stream(), out);
                out.push((c, c.start(), c.end()));
            }
            other => {
                let s = other.span();
                out.push((s, s.start(), s.end()));
            }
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
}
