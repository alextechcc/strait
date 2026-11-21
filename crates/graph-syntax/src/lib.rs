//! The parser of the language as `Language.md` (the book) writes it (`book`): Rust tokens in,
//! a syntax tree out. No rule depends on spacing.

use proc_macro2::Span;

pub mod book;

#[derive(Debug, Clone)]
pub struct SynError {
    pub code: &'static str,
    pub msg: String,
    pub span: Span,
}

type R<T> = Result<T, SynError>;

fn err<T>(code: &'static str, span: Span, msg: impl Into<String>) -> R<T> {
    Err(SynError {
        code,
        msg: msg.into(),
        span,
    })
}

/// The text of a string literal's escapes, written out.
pub(crate) fn unescape(s: &str, span: Span) -> R<String> {
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('0') => out.push('\0'),
            Some('\\') => out.push('\\'),
            Some('"') => out.push('"'),
            Some('\'') => out.push('\''),
            Some('x') => {
                let h: String = it.by_ref().take(2).collect();
                let v = u8::from_str_radix(&h, 16).map_err(|_| SynError {
                    code: "E-LITERAL",
                    msg: "bad \\x escape".into(),
                    span,
                })?;
                out.push(v as char);
            }
            Some('u') => {
                it.next();
                let h: String = it
                    .by_ref()
                    .take_while(|c| *c != '}')
                    .filter(|c| *c != '_')
                    .collect();
                let v = u32::from_str_radix(&h, 16)
                    .ok()
                    .and_then(char::from_u32)
                    .ok_or_else(|| SynError {
                        code: "E-LITERAL",
                        msg: "bad \\u escape".into(),
                        span,
                    })?;
                out.push(v);
            }
            Some('\n') => {
                while matches!(it.peek(), Some(c) if c.is_whitespace()) {
                    it.next();
                }
            }
            _ => return err("E-LITERAL", span, "unknown escape in string"),
        }
    }
    Ok(out)
}
