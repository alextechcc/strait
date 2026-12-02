//! What the library's text steps give a set of texts written as a regex (`upper`, `lower`,
//! `trim`, `len` of a text given while running): the set of what the step gives each text of
//! it, worked out on the regex's tree (`regex-syntax`'s `Hir`). The evaluator keeps all it
//! knows about a set (CLAUDE.md): `upper` of a text in `r"[a-z]+"` is in `r"[A-Z]+"`, and
//! `f"<{s}>".len` is at least 2, not all of `Str` and every length.
//!
//! - **`upper`** maps each character on its own (Rust's `to_uppercase`, which the library's
//!   `upper` is: `ß` to `SS`), so the texts it gives are the regex with each character and
//!   each class mapped: exactly that set.
//! - **`lower`** does too, but for `Σ`, which `to_lowercase` makes `ς` at the end of a word
//!   and `σ` elsewhere: it is mapped to both, so the set is a little wider than the texts the
//!   step gives (still one the value is in).
//! - **`trim`** takes away the white space at either end (`char::is_whitespace`, the regex
//!   `\s`). Where the regex is white space, then texts that neither start nor end with white
//!   space, then white space (`r" ?[a-z]+"`), the trimmed texts are exactly the middle
//!   (`[a-z]+`). Otherwise they are in the texts that neither start nor end with white space,
//!   which is exactly what `trim` gives of `Str`, and wider than it gives of other sets.
//! - **`len`** counts characters: the fewest and the most a text of the regex has, from the
//!   tree, are the ends of a range the length is in (exact ends; the lengths between them are
//!   not all there for every regex: `(ab)+` has only even ones).
//!
//! A class of very many characters (`.`, `\w`) is not mapped: the step's value is then in all
//! of `Str`, wider than the texts it gives. (What that costs to work out grows with the
//! characters, and the mapped class with the ranges they fall in.)

use regex_syntax::hir::{Class, ClassUnicode, ClassUnicodeRange, Hir, HirKind, Repetition};

/// The most characters of a class mapped by `upper` or `lower`: a wider class is left
/// unmapped (the value is in `Str`).
const MAX_CLASS_CHARS: u32 = 1 << 14;

/// The longest pattern a step makes: a longer one is not kept (the value is in `Str`).
const MAX_PATTERN: usize = 4096;

/// The texts with no white space at either end: what `trim` gives of every text.
pub(crate) const NO_SPACE_AT_ENDS: &str = r"(?:\S(?:(?s:.*)\S)?)?";

fn parse(pat: &str) -> Option<Hir> {
    regex_syntax::ParserBuilder::new().build().parse(pat).ok()
}

/// What a pattern says, as a regex the evaluator keeps: `None` when too long.
fn kept(h: &Hir) -> Option<String> {
    let s = h.to_string();
    (s.len() <= MAX_PATTERN).then_some(s)
}

// ------------------------------------------------------------------ as the language writes it

/// A set of texts kept as a regex, as the language writes such a set: the texts written out
/// with each part that varies as its set, `f"<p>{Str}</p>"` (the texts a template writes),
/// `"on" | "off"`, `f"wanted {Str}: {"heating" | "off"}"`. `None` when a part is no text
/// written, no `Str` (every text) and no choice of those: a class of characters, a repetition
/// (`[a-z]+`), which only a regex writes.
pub(crate) fn readable(pat: &str) -> Option<String> {
    let h = parse(pat)?;
    let t = texts_text(&h)?;
    (t.len() <= MAX_PATTERN).then_some(t)
}

/// A part of a set of texts written out: text, or a part that varies, as its set.
enum Bit {
    Written(String),
    Varies(String),
}

/// Whether a class is every character (`(?s:.)`).
fn every_char(h: &Hir) -> bool {
    match h.kind() {
        HirKind::Class(Class::Unicode(c)) => c.ranges().iter().map(|r| r.end() as u32 - r.start() as u32 + 1).sum::<u32>() >= 0x10F800,
        _ => false,
    }
}

fn bits(h: &Hir, out: &mut Vec<Bit>) -> Option<()> {
    match h.kind() {
        HirKind::Empty => {}
        HirKind::Literal(l) => out.push(Bit::Written(String::from_utf8(l.0.to_vec()).ok()?)),
        HirKind::Capture(c) => bits(&c.sub, out)?,
        HirKind::Concat(xs) => {
            for x in xs {
                bits(x, out)?;
            }
        }
        HirKind::Repetition(r) if r.min == 0 && r.max.is_none() && every_char(&r.sub) => out.push(Bit::Varies("Str".into())),
        // a few characters: the choice of each
        HirKind::Class(Class::Unicode(c)) if c.ranges().iter().map(|r| r.end() as u32 - r.start() as u32 + 1).sum::<u32>() <= 8 => {
            let chars: Vec<char> = c.ranges().iter().flat_map(|r| r.start()..=r.end()).collect();
            out.push(match chars.as_slice() {
                [ch] => Bit::Written(ch.to_string()),
                _ => Bit::Varies(chars.iter().map(|ch| quoted(&ch.to_string(), false)).collect::<Vec<_>>().join(" | ")),
            });
        }
        HirKind::Alternation(xs) => {
            let each: Option<Vec<String>> = xs.iter().map(texts_text).collect();
            out.push(Bit::Varies(each?.join(" | ")));
        }
        _ => return None,
    }
    Some(())
}

/// A text written in quotes (`in_format`: in `f"…"`, where a brace is written twice).
fn quoted(t: &str, in_format: bool) -> String {
    let mut s = String::from("\"");
    for c in t.chars() {
        match c {
            '"' => s.push_str("\\\""),
            '\\' => s.push_str("\\\\"),
            '\n' => s.push_str("\\n"),
            '\t' => s.push_str("\\t"),
            '{' if in_format => s.push_str("{{"),
            '}' if in_format => s.push_str("}}"),
            c => s.push(c),
        }
    }
    s.push('"');
    s
}

/// One set of texts (a union's member is one): `"text"`, `Str`, or `f"…{…}…"`.
fn texts_text(h: &Hir) -> Option<String> {
    if let HirKind::Alternation(xs) = h.kind() {
        let each: Option<Vec<String>> = xs.iter().map(texts_text).collect();
        return Some(each?.join(" | "));
    }
    let mut bs = Vec::new();
    bits(h, &mut bs)?;
    // (written texts side by side are one text)
    let mut merged: Vec<Bit> = Vec::new();
    for b in bs {
        match (merged.last_mut(), b) {
            (Some(Bit::Written(a)), Bit::Written(b)) => a.push_str(&b),
            (_, b) => merged.push(b),
        }
    }
    Some(match merged.as_slice() {
        [] => "\"\"".into(),
        [Bit::Written(t)] => quoted(t, false),
        [Bit::Varies(v)] => v.clone(),
        _ => {
            let mut s = String::from("f");
            let mut text = String::new();
            for b in &merged {
                match b {
                    Bit::Written(t) => {
                        let q = quoted(t, true);
                        text.push_str(&q[1..q.len() - 1]);
                    }
                    Bit::Varies(v) => text.push_str(&format!("{{{v}}}")),
                }
            }
            s.push('"');
            s.push_str(&text);
            s.push('"');
            s
        }
    })
}

// ------------------------------------------------------------------ len

/// The fewest characters of a text the pattern matches, and the most (`None`: no most).
/// `None` when no text matches, or the pattern matches bytes that are not text.
pub(crate) fn char_len_bounds(pat: &str) -> Option<(u64, Option<u64>)> {
    match bounds(&parse(pat)?)? {
        Lens::Nothing => None,
        Lens::Between(lo, hi) => Some((lo, hi)),
    }
}

/// The lengths of the texts a part of a pattern matches: none, or from one number to another.
#[derive(Clone, Copy)]
enum Lens {
    Nothing,
    Between(u64, Option<u64>),
}

fn bounds(h: &Hir) -> Option<Lens> {
    use Lens::*;
    Some(match h.kind() {
        HirKind::Empty | HirKind::Look(_) => Between(0, Some(0)),
        HirKind::Literal(l) => {
            let n = std::str::from_utf8(&l.0).ok()?.chars().count() as u64;
            Between(n, Some(n))
        }
        HirKind::Class(Class::Unicode(c)) if c.ranges().is_empty() => Nothing,
        HirKind::Class(Class::Unicode(_)) => Between(1, Some(1)),
        HirKind::Class(Class::Bytes(c)) if c.ranges().is_empty() => Nothing,
        // a byte below 128 is a character; others are parts of one
        HirKind::Class(Class::Bytes(c)) if c.ranges().iter().all(|r| r.end() < 0x80) => Between(1, Some(1)),
        HirKind::Class(Class::Bytes(_)) => return None,
        HirKind::Repetition(r) => match bounds(&r.sub)? {
            Nothing if r.min == 0 => Between(0, Some(0)),
            Nothing => Nothing,
            Between(lo, hi) => Between(
                lo.saturating_mul(u64::from(r.min)),
                match (hi, r.max) {
                    (Some(0), _) => Some(0),
                    (Some(h), Some(m)) => Some(h.saturating_mul(u64::from(m))),
                    _ => None,
                },
            ),
        },
        HirKind::Capture(c) => bounds(&c.sub)?,
        HirKind::Concat(hs) => {
            let (mut lo, mut hi) = (0u64, Some(0u64));
            for h in hs {
                match bounds(h)? {
                    Nothing => return Some(Nothing),
                    Between(a, b) => {
                        lo = lo.saturating_add(a);
                        hi = hi.zip(b).map(|(x, y)| x.saturating_add(y));
                    }
                }
            }
            Between(lo, hi)
        }
        HirKind::Alternation(hs) => {
            let mut acc = Nothing;
            for h in hs {
                acc = match (acc, bounds(h)?) {
                    (Nothing, x) | (x, Nothing) => x,
                    (Between(a, b), Between(c, d)) => Between(a.min(c), b.zip(d).map(|(x, y)| x.max(y))),
                };
            }
            acc
        }
    })
}

// ------------------------------------------------------------------ upper, lower

/// The pattern of the texts `upper` (or `lower`) gives of the texts `pat` matches. `None` when
/// they are not worked out here (a class of very many characters, a word boundary, bytes that
/// are not text): the value is then in `Str`.
pub(crate) fn case_image(pat: &str, upper: bool) -> Option<String> {
    kept(&case_hir(&parse(pat)?, upper)?)
}

/// What the step gives one character: one character, or several (`ß` to `SS`).
fn char_image(c: char, upper: bool) -> Vec<char> {
    if upper {
        c.to_uppercase().collect()
    } else {
        c.to_lowercase().collect()
    }
}

fn case_hir(h: &Hir, upper: bool) -> Option<Hir> {
    Some(match h.kind() {
        HirKind::Empty => Hir::empty(),
        // a word boundary, or the start of a line, need not be where it was once the letters
        // change: not worked out
        HirKind::Look(_) => return None,
        HirKind::Literal(l) => {
            let s = std::str::from_utf8(&l.0).ok()?;
            Hir::concat(s.chars().map(|c| one_char_image(c, upper)).collect())
        }
        HirKind::Class(Class::Unicode(c)) => class_image(c, upper)?,
        HirKind::Class(Class::Bytes(c)) if c.ranges().iter().all(|r| r.end() < 0x80) => {
            let u = ClassUnicode::new(c.ranges().iter().map(|r| ClassUnicodeRange::new(char::from(r.start()), char::from(r.end()))));
            class_image(&u, upper)?
        }
        HirKind::Class(Class::Bytes(_)) => return None,
        HirKind::Repetition(r) => Hir::repetition(Repetition {
            min: r.min,
            max: r.max,
            greedy: r.greedy,
            sub: Box::new(case_hir(&r.sub, upper)?),
        }),
        HirKind::Capture(c) => case_hir(&c.sub, upper)?,
        HirKind::Concat(hs) => Hir::concat(hs.iter().map(|h| case_hir(h, upper)).collect::<Option<_>>()?),
        HirKind::Alternation(hs) => Hir::alternation(hs.iter().map(|h| case_hir(h, upper)).collect::<Option<_>>()?),
    })
}

/// The texts the step gives one character, as a pattern: `Σ` lowered is `σ` or `ς`.
fn one_char_image(c: char, upper: bool) -> Hir {
    if !upper && c == 'Σ' {
        return Hir::class(Class::Unicode(ClassUnicode::new([
            ClassUnicodeRange::new('ς', 'ς'),
            ClassUnicodeRange::new('σ', 'σ'),
        ])));
    }
    let s: String = char_image(c, upper).into_iter().collect();
    Hir::literal(s.into_bytes())
}

/// A class mapped character by character: the characters that give one character, as a
/// class, and those that give several, beside it.
fn class_image(c: &ClassUnicode, upper: bool) -> Option<Hir> {
    let count: u32 = c.ranges().iter().map(|r| r.end() as u32 - r.start() as u32 + 1).sum();
    if count > MAX_CLASS_CHARS {
        return None;
    }
    let mut ranges: Vec<(char, char)> = Vec::new();
    let mut push = |x: char| match ranges.last_mut() {
        Some((_, e)) if (*e as u32) + 1 == x as u32 => *e = x,
        _ => ranges.push((x, x)),
    };
    let mut several: Vec<String> = Vec::new();
    for r in c.ranges() {
        for cp in r.start() as u32..=r.end() as u32 {
            let Some(ch) = char::from_u32(cp) else { continue };
            if !upper && ch == 'Σ' {
                push('ς');
                push('σ');
                continue;
            }
            match char_image(ch, upper).as_slice() {
                [one] => push(*one),
                more => several.push(more.iter().collect()),
            }
        }
    }
    several.sort();
    several.dedup();
    let class = Hir::class(Class::Unicode(ClassUnicode::new(ranges.into_iter().map(|(a, b)| ClassUnicodeRange::new(a, b)))));
    if several.is_empty() {
        return Some(class);
    }
    let mut alts = vec![class];
    alts.extend(several.into_iter().map(|s| Hir::literal(s.into_bytes())));
    Some(Hir::alternation(alts))
}

// ------------------------------------------------------------------ trim

/// The pattern of the texts `trim` gives of the texts `pat` matches, given whether some text
/// of one pattern is in another (`meets`, the automata of `regex.rs`). `None` when the
/// pattern does not read.
pub(crate) fn trim_image(pat: &str, meets: impl Fn(&str, &str) -> Option<bool>) -> Option<String> {
    let h = parse(pat)?;
    let space = match parse(r"\s")?.into_kind() {
        HirKind::Class(Class::Unicode(c)) => c,
        _ => return None,
    };
    let mut h = &h;
    while let HirKind::Capture(c) = h.kind() {
        h = &c.sub;
    }
    let items: Vec<Hir> = match h.kind() {
        HirKind::Concat(hs) => hs.clone(),
        _ => vec![h.clone()],
    };
    // white space at either end (each part matching some text, all white space) goes; what is
    // left, when none of its texts starts or ends with white space, is what `trim` gives
    let (mut a, mut b) = (0, items.len());
    while a < b && only_space(&items[a], &space) {
        a += 1;
    }
    while b > a && only_space(&items[b - 1], &space) {
        b -= 1;
    }
    let middle = Hir::concat(items[a..b].to_vec());
    if let Some(m) = kept(&middle) {
        if meets(&m, r"(?s:\s.*|.*\s)") == Some(false) {
            return Some(m);
        }
    }
    Some(NO_SPACE_AT_ENDS.to_string())
}

/// Whether a part of a pattern matches some text, and only texts of white space.
fn only_space(h: &Hir, space: &ClassUnicode) -> bool {
    match h.kind() {
        HirKind::Empty => true,
        HirKind::Look(_) => false,
        HirKind::Literal(l) => std::str::from_utf8(&l.0).is_ok_and(|s| s.chars().all(char::is_whitespace)),
        HirKind::Class(Class::Unicode(c)) => {
            let mut d = c.clone();
            d.difference(space);
            !c.ranges().is_empty() && d.ranges().is_empty()
        }
        HirKind::Class(Class::Bytes(c)) => {
            !c.ranges().is_empty()
                && c.ranges().iter().all(|r| (r.start()..=r.end()).all(|b| b < 0x80 && char::from(b).is_whitespace()))
        }
        HirKind::Repetition(r) => r.max == Some(0) || only_space(&r.sub, space) || (r.min == 0 && matches!(bounds(&r.sub), Some(Lens::Nothing))),
        HirKind::Capture(c) => only_space(&c.sub, space),
        HirKind::Concat(hs) => hs.iter().all(|h| only_space(h, space)),
        HirKind::Alternation(hs) => hs.iter().all(|h| only_space(h, space)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_of_patterns() {
        assert_eq!(char_len_bounds(r"<(?s:.*)>"), Some((2, None)));
        assert_eq!(char_len_bounds(r"ab|abcd"), Some((2, Some(4))));
        assert_eq!(char_len_bounds(r"é[a-z]{2,3}"), Some((3, Some(4))));
        assert_eq!(char_len_bounds(r"(?:x)*"), Some((0, None)));
        assert_eq!(char_len_bounds(r"[a&&b]"), None);
    }

    /// A set of texts as the language writes it: a template's texts, a choice, never a regex.
    #[test]
    fn sets_of_texts_readable() {
        let any = r"(?s:.*)";
        assert_eq!(readable(&format!("<div><p>{any}</p>(?:heating|off)</div>")).as_deref(), Some(r#"f"<div><p>{Str}</p>{"heating" | "off"}</div>""#));
        assert_eq!(readable(r"on|off").as_deref(), Some(r#""on" | "off""#));
        assert_eq!(readable(any).as_deref(), Some("Str"));
        assert_eq!(readable(&format!(r#"\{{"a": {any}\}}"#)).as_deref(), Some(r#"f"{{\"a\": {Str}}}""#));
        assert_eq!(readable(r"[a-z]+"), None);
    }

    /// Every text a few samples of each set give agrees with the pattern the step makes.
    #[test]
    fn steps_agree_with_rust_on_samples() {
        let matches = |p: &str, t: &str| regex::Regex::new(&format!("^(?:{p})$")).unwrap().is_match(t);
        for (pat, samples) in [
            (r"[a-z]+", &["a", "zz"][..]),
            (r"[a-zß]+", &["straße", "ß"][..]),
            (r"[a-zß]+ ?x", &["ß x", "abx"][..]),
            (r"(?i)hello", &["HeLLo", "hello"][..]),
            (r"Σ[α-ω]*", &["Σα", "Σ"][..]),
        ] {
            let up = case_image(pat, true).unwrap();
            let low = case_image(pat, false).unwrap();
            for s in samples {
                assert!(matches(pat, s), "{pat} {s}");
                assert!(matches(&up, &s.to_uppercase()), "{up} {s}");
                assert!(matches(&low, &s.to_lowercase()), "{low} {s}");
            }
        }
        assert!(!matches(&case_image(r"[a-z]+", true).unwrap(), "a"));
        // the trimmed texts: exactly the middle where the ends are white space
        let no = |_: &str, _: &str| Some(false);
        assert_eq!(trim_image(r" ?[a-z]+", no).as_deref(), Some("[a-z]+"));
        let yes = |_: &str, _: &str| Some(true);
        assert_eq!(trim_image(r"(?s:.*)", yes).as_deref(), Some(NO_SPACE_AT_ENDS));
        for t in ["", "a", "a b", "ab"] {
            assert!(matches(NO_SPACE_AT_ENDS, t), "{t}");
        }
        for t in [" ", " a", "a\n"] {
            assert!(!matches(NO_SPACE_AT_ENDS, t), "{t}");
        }
    }
}
