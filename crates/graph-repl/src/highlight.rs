//! Colours for the terminal REPL (ANSI): texts, numbers, words of the language and comments.
//! The holes of `f"…"` (book section 2) are code, coloured as code; their braces
//! and specs stand apart from the text around them.

const TEXT: &str = "\x1b[32m";
const NUM: &str = "\x1b[36m";
const WORD: &str = "\x1b[35m";
const HOLE: &str = "\x1b[33m";
const COMMENT: &str = "\x1b[2m";
const END: &str = "\x1b[0m";

const WORDS: &[&str] = &[
    "match", "for", "in", "is", "and", "or", "not", "export", "include", "extern", "id", "as",
    "never", "true", "false",
];

/// The line with ANSI colours.
pub fn highlight(src: &str) -> String {
    let cs: Vec<char> = src.chars().collect();
    let mut out = String::new();
    code(&cs, false, &mut out);
    out
}

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn paint(out: &mut String, colour: &str, cs: &[char]) {
    out.push_str(colour);
    out.extend(cs);
    out.push_str(END);
}

/// Code: the line itself, or the code of a hole (`inner`, where a quote is written `\"`).
fn code(cs: &[char], inner: bool, out: &mut String) {
    let quote = |k: usize| {
        if inner {
            cs.get(k) == Some(&'\\') && cs.get(k + 1) == Some(&'"')
        } else {
            cs.get(k) == Some(&'"')
        }
    };
    let q = if inner { 2 } else { 1 };
    // a `:` alone at `k` (not `::`): what stands before it is a name (`for: "x"`,
    // `"data-row": 4`), not a word of the language or a text
    let colon = |k: usize| cs.get(k) == Some(&':') && cs.get(k + 1) != Some(&':');
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        let starts_word = i == 0 || !word_char(cs[i - 1]);
        if !inner && c == '/' && cs.get(i + 1) == Some(&'/') {
            let j = (i..cs.len()).find(|k| cs[*k] == '\n').unwrap_or(cs.len());
            paint(out, COMMENT, &cs[i..j]);
            i = j;
        } else if c == 'f' && starts_word && quote(i + 1) {
            i = template(cs, i, inner, out);
        } else if quote(i) || (c == 'r' && starts_word && quote(i + 1)) {
            let mut j = i + if c == 'r' { 1 } else { 0 } + q;
            while j < cs.len() && !quote(j) {
                j += if cs[j] == '\\' && !inner { 2 } else { 1 };
            }
            let j = (j + q).min(cs.len());
            if c == '"' && colon(j) {
                out.extend(&cs[i..j]);
            } else {
                paint(out, TEXT, &cs[i..j]);
            }
            i = j;
        } else if c.is_ascii_digit() && starts_word {
            let mut j = i;
            while j < cs.len()
                && (cs[j].is_ascii_digit()
                    || cs[j] == '_'
                    || (cs[j] == '.' && cs.get(j + 1).is_some_and(|d| d.is_ascii_digit())))
            {
                j += 1;
            }
            paint(out, NUM, &cs[i..j]);
            i = j;
        } else if word_char(c) {
            let mut j = i;
            while j < cs.len() && word_char(cs[j]) {
                j += 1;
            }
            let w: String = cs[i..j].iter().collect();
            if WORDS.contains(&w.as_str()) && !colon(j) {
                paint(out, WORD, &cs[i..j]);
            } else {
                out.push_str(&w);
            }
            i = j;
        } else {
            out.push(c);
            i += 1;
        }
    }
}

/// `f"…"` at `i`: its text, and each hole's code coloured as code. Gives where it
/// ends.
fn template(cs: &[char], i: usize, inner: bool, out: &mut String) -> usize {
    let quote = |k: usize| {
        if inner {
            cs.get(k) == Some(&'\\') && cs.get(k + 1) == Some(&'"')
        } else {
            cs.get(k) == Some(&'"')
        }
    };
    let q = if inner { 2 } else { 1 };
    let mut j = i + 1 + q;
    paint(out, TEXT, &cs[i..j]);
    let mut run = j;
    while j < cs.len() && !quote(j) {
        let c = cs[j];
        if (c == '{' || c == '}') && cs.get(j + 1) == Some(&c) {
            j += 2;
        } else if c == '{' {
            paint(out, TEXT, &cs[run..j]);
            j = hole(cs, j, out);
            run = j;
        } else if c == '\\' && !inner {
            j += 2;
        } else {
            j += 1;
        }
    }
    let end = (j + q).min(cs.len());
    paint(out, TEXT, &cs[run.min(end)..end]);
    end
}

/// The hole at `i` (its `{`): the brace, the code, the spec, the `}`. Gives where it ends.
fn hole(cs: &[char], i: usize, out: &mut String) -> usize {
    let (mut j, mut depth, mut in_text) = (i + 1, 0usize, false);
    let mut colon = None;
    while j < cs.len() {
        let c = cs[j];
        if c == '\\' && cs.get(j + 1) == Some(&'"') {
            in_text = !in_text;
            j += 2;
            continue;
        }
        if c == '"' && !in_text {
            break;
        }
        if !in_text {
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' => depth = depth.saturating_sub(1),
                '}' if depth == 0 => break,
                '}' => depth -= 1,
                ':' if depth == 0 => {
                    colon = Some(j);
                    break;
                }
                _ => {}
            }
        }
        j += 1;
    }
    let code_end = j;
    let mut end = j;
    if colon.is_some() {
        while end < cs.len() && cs[end] != '}' && cs[end] != '"' {
            end += 1;
        }
    }
    paint(out, HOLE, &cs[i..i + 1]);
    code(&cs[i + 1..code_end], true, out);
    if end > code_end {
        paint(out, HOLE, &cs[code_end..end]);
    }
    if cs.get(end) == Some(&'}') {
        paint(out, HOLE, &cs[end..end + 1]);
        end += 1;
    }
    end
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(s: &str) -> String {
        let mut out = String::new();
        let mut it = s.chars();
        while let Some(c) = it.next() {
            if c == '\x1b' {
                for d in it.by_ref() {
                    if d == 'm' {
                        break;
                    }
                }
            } else {
                out.push(c);
            }
        }
        out
    }

    #[test]
    fn colours_change_no_character() {
        for s in [
            "x: f\"{a} of {b:?}\"; // note",
            "page: Html: f\"<p>{c.kind}</p>{{x}}\";",
            "f\"{(join: { parts: xs, by: \\\", \\\" }).text:>w$}\"",
            "f\"{a",
            "r\"[a-z]+\" 12.5 match",
        ] {
            assert_eq!(plain(&highlight(s)), s);
        }
    }

    #[test]
    fn holes_are_code() {
        let h = highlight("f\"n={match x {}:>4}!\"");
        // the word inside the hole is a word of the language, not text
        assert!(h.contains(&format!("{WORD}match{END}")), "{h:?}");
        assert!(h.contains(&format!("{HOLE}:>4{END}")), "{h:?}");
        assert!(
            h.starts_with(&format!("{TEXT}f\"{END}{TEXT}n={END}{HOLE}{{{END}")),
            "{h:?}"
        );
        let h = highlight("f\"<b>{x}</b>\"");
        assert!(h.contains(&format!("{HOLE}{{{END}x{HOLE}}}{END}")), "{h:?}");
    }

    #[test]
    fn a_name_before_its_colon_is_plain() {
        // a word of the language or a quoted name, as a field's name
        let h = highlight("label: { for: \"q\", \"data-row\": 4, x: a in b }");
        assert!(h.contains(" for: "), "{h:?}");
        assert!(h.contains(" \"data-row\": "), "{h:?}");
        assert!(h.contains(&format!("{TEXT}\"q\"{END}")), "{h:?}");
        assert!(h.contains(&format!("{WORD}in{END}")), "{h:?}");
    }
}
