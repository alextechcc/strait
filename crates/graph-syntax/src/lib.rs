//! The parser of the language as the book (`book/src`) writes it (`book`): Rust tokens in,
//! a syntax tree out. No rule depends on spacing.

extern crate proc_macro;

use proc_macro2::{LexError, Span, TokenStream};

pub mod book;
mod error;
pub use error::{Error, ErrorData, Fix};
pub mod fmtspec;
pub mod format;
pub mod notebook;

/// The tokens of a program's text. Inside `graph!` the text is read by Rust's own tokenizer,
/// which refuses `f"…"` (Rust reserves such prefixes): there a space is put after
/// the `f` first, which the parser reads the same (section 2). Only lines are kept
/// there, as every span inside `graph!` is the macro's.
pub fn tokens(src: &str) -> Result<TokenStream, LexError> {
    if proc_macro::is_available() {
        space_prefixes(src).parse()
    } else {
        src.parse()
    }
}

/// Whether this runs inside a procedural macro (`graph!`), where the tokens of a text read
/// by `tokens` all have the invocation's span.
pub fn in_macro() -> bool {
    proc_macro::is_available()
}

/// The tokens with every span set to `span`, groups too: inside `graph!` an included file's
/// tokens are given the span of the `include` statement that reads it, so that what Rust
/// reports about them points at that statement, not at the whole invocation.
pub fn respan(ts: TokenStream, span: Span) -> TokenStream {
    ts.into_iter()
        .map(|mut t| {
            if let proc_macro2::TokenTree::Group(g) = &t {
                let mut ng = proc_macro2::Group::new(g.delimiter(), respan(g.stream(), span));
                ng.set_span(span);
                t = proc_macro2::TokenTree::Group(ng);
            } else {
                t.set_span(span);
            }
            t
        })
        .collect()
}

/// The text with a space between each `f` or `t` and the `"` of a text it begins.
pub fn space_prefixes(src: &str) -> String {
    let cs: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        let next = cs.get(i + 1).copied();
        if c == '/' && next == Some('/') {
            while i < cs.len() && cs[i] != '\n' {
                out.push(cs[i]);
                i += 1;
            }
            continue;
        }
        if c == '/' && next == Some('*') {
            let mut depth = 0;
            while i < cs.len() {
                if cs[i] == '/' && cs.get(i + 1) == Some(&'*') {
                    depth += 1;
                    out.push_str("/*");
                    i += 2;
                } else if cs[i] == '*' && cs.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    out.push_str("*/");
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    out.push(cs[i]);
                    i += 1;
                }
            }
            continue;
        }
        let starts = i == 0 || !word(cs[i - 1]);
        if c == 'r' && starts && matches!(next, Some('"') | Some('#')) {
            // a raw text: up to its `"` and as many `#`
            let mut j = i + 1;
            while cs.get(j) == Some(&'#') {
                j += 1;
            }
            if cs.get(j) == Some(&'"') {
                let hashes = j - i - 1;
                j += 1;
                while j < cs.len()
                    && !(cs[j] == '"' && (1..=hashes).all(|k| cs.get(j + k) == Some(&'#')))
                {
                    j += 1;
                }
                let end = (j + 1 + hashes).min(cs.len());
                out.extend(&cs[i..end]);
                i = end;
                continue;
            }
        }
        if c == 'f' && starts && next == Some('"') {
            out.push(c);
            out.push(' ');
            i += 1;
            continue;
        }
        if c == '"' {
            out.push(c);
            i += 1;
            while i < cs.len() && cs[i] != '"' {
                if cs[i] == '\\' && i + 1 < cs.len() {
                    out.push(cs[i]);
                    i += 1;
                }
                out.push(cs[i]);
                i += 1;
            }
            if i < cs.len() {
                out.push('"');
                i += 1;
            }
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

#[cfg(test)]
mod prefix_tests {
    #[test]
    fn spaces_only_the_prefixes_of_texts() {
        // (`t"…"` is no text with holes: no longer spaced)
        assert_eq!(
            super::space_prefixes(
                "a: f\"{x}\"; b: t\"y\" // f\"no\"\nc: \"f\\\"\"; elf\"q\"; r\"t\"; /* t\"z\" */"
            ),
            "a: f \"{x}\"; b: t\"y\" // f\"no\"\nc: \"f\\\"\"; elf\"q\"; r\"t\"; /* t\"z\" */"
        );
    }
}

type R<T> = Result<T, Error>;

fn err<T>(code: &'static str, span: Span, msg: impl Into<String>) -> R<T> {
    Err(Error::new(code, span, msg))
}

/// The text of a string literal's escapes, written out.
pub(crate) fn unescape(s: &str, span: Span) -> R<String> {
    Ok(unescape_chars(s, span)?
        .into_iter()
        .map(|(c, _)| c)
        .collect())
}

/// The characters of a string literal's text with its escapes written out, each with the
/// position (in characters) in `s` of the first character it was written with.
pub(crate) fn unescape_chars(s: &str, span: Span) -> R<Vec<(char, usize)>> {
    let mut out = Vec::new();
    let mut it = s.chars().enumerate().peekable();
    while let Some((at, c)) = it.next() {
        if c != '\\' {
            out.push((c, at));
            continue;
        }
        match it.next().map(|(_, c)| c) {
            Some('n') => out.push(('\n', at)),
            Some('t') => out.push(('\t', at)),
            Some('r') => out.push(('\r', at)),
            Some('0') => out.push(('\0', at)),
            Some('\\') => out.push(('\\', at)),
            Some('"') => out.push(('"', at)),
            Some('\'') => out.push(('\'', at)),
            Some('x') => {
                let h: String = it.by_ref().take(2).map(|(_, c)| c).collect();
                let v = u8::from_str_radix(&h, 16)
                    .map_err(|_| Error::new("E-LITERAL", span, "bad \\x escape"))?;
                out.push((v as char, at));
            }
            Some('u') => {
                it.next();
                let h: String = it
                    .by_ref()
                    .map(|(_, c)| c)
                    .take_while(|c| *c != '}')
                    .filter(|c| *c != '_')
                    .collect();
                let v = u32::from_str_radix(&h, 16)
                    .ok()
                    .and_then(char::from_u32)
                    .ok_or_else(|| Error::new("E-LITERAL", span, "bad \\u escape"))?;
                out.push((v, at));
            }
            Some('\n') => {
                while matches!(it.peek(), Some((_, c)) if c.is_whitespace()) {
                    it.next();
                }
            }
            _ => return err("E-LITERAL", span, "unknown escape in string"),
        }
    }
    Ok(out)
}
