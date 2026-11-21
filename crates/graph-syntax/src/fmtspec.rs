//! Rust's format texts (`std::fmt`), as the library's `format` reads them (section 10): the
//! pieces of a text, and the spec after the `:` of a hole. Shared by `f"…"` and `t"…"` (which
//! check their specs while parsing) and by `format` in the evaluator.

use std::fmt;

/// A width or a precision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Count {
    /// Written out: `8`.
    Lit(usize),
    /// `1$`: the member of `with` at that position.
    Index(usize),
    /// `width$`: a name. `f"…"` turns it into a position; `format` itself has no names.
    Name(String),
    /// `.*`: the precision is the next member of `with`, before the value.
    Star,
}

/// What a hole writes: Rust's traits `Display`, `Debug`, `LowerHex` and the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `{}`
    Display,
    /// `{:?}`
    Debug,
    /// `{:x?}`
    DebugLowerHex,
    /// `{:X?}`
    DebugUpperHex,
    /// `{:x}`
    LowerHex,
    /// `{:X}`
    UpperHex,
    /// `{:o}`
    Octal,
    /// `{:b}`
    Binary,
    /// `{:e}`
    LowerExp,
    /// `{:E}`
    UpperExp,
}

impl Kind {
    pub fn text(self) -> &'static str {
        match self {
            Kind::Display => "",
            Kind::Debug => "?",
            Kind::DebugLowerHex => "x?",
            Kind::DebugUpperHex => "X?",
            Kind::LowerHex => "x",
            Kind::UpperHex => "X",
            Kind::Octal => "o",
            Kind::Binary => "b",
            Kind::LowerExp => "e",
            Kind::UpperExp => "E",
        }
    }
    pub fn is_debug(self) -> bool {
        matches!(
            self,
            Kind::Debug | Kind::DebugLowerHex | Kind::DebugUpperHex
        )
    }
    /// The kinds that write a whole number in a base: `x X o b`, and `x? X?`.
    pub fn radix(self) -> Option<u32> {
        match self {
            Kind::LowerHex | Kind::UpperHex | Kind::DebugLowerHex | Kind::DebugUpperHex => Some(16),
            Kind::Octal => Some(8),
            Kind::Binary => Some(2),
            _ => None,
        }
    }
}

/// The spec of a hole: `[[fill]align][sign]['#']['0'][width]['.' precision][kind]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spec {
    pub fill: char,
    pub align: Option<char>,
    /// `+`: a sign on numbers that are not negative too.
    pub plus: bool,
    /// `-`: accepted, and does nothing, as in Rust.
    pub minus: bool,
    /// `#`: the other form (`0x` before hex, `{:#?}` the whole value).
    pub alt: bool,
    /// `0`: a number padded with zeros after its sign.
    pub zero: bool,
    pub width: Option<Count>,
    pub precision: Option<Count>,
    pub kind: Kind,
}

impl Default for Spec {
    fn default() -> Self {
        Spec {
            fill: ' ',
            align: None,
            plus: false,
            minus: false,
            alt: false,
            zero: false,
            width: None,
            precision: None,
            kind: Kind::Display,
        }
    }
}

impl Spec {
    /// Whether the hole is a plain `{}`.
    pub fn is_plain(&self) -> bool {
        *self == Spec::default()
    }
}

impl fmt::Display for Count {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Count::Lit(n) => write!(f, "{n}"),
            Count::Index(n) => write!(f, "{n}$"),
            Count::Name(n) => write!(f, "{n}$"),
            Count::Star => write!(f, "*"),
        }
    }
}

/// The spec as Rust writes it, without the `:` (empty for a plain `{}`).
impl fmt::Display for Spec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(a) = self.align {
            if self.fill != ' ' {
                write!(f, "{}", self.fill)?;
            }
            write!(f, "{a}")?;
        }
        if self.plus {
            write!(f, "+")?;
        }
        if self.minus {
            write!(f, "-")?;
        }
        if self.alt {
            write!(f, "#")?;
        }
        if self.zero {
            write!(f, "0")?;
        }
        if let Some(w) = &self.width {
            write!(f, "{w}")?;
        }
        if let Some(p) = &self.precision {
            write!(f, ".{p}")?;
        }
        write!(f, "{}", self.kind.text())
    }
}

/// The largest width or precision, as in Rust.
pub const MAX_COUNT: usize = 65535;

fn is_ident_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}
fn is_ident(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

/// Reads a spec (the text after the `:` of a hole). The message says what is wrong.
pub fn parse_spec(s: &str) -> Result<Spec, String> {
    let cs: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut sp = Spec::default();
    let is_align = |c: Option<&char>| matches!(c, Some('<' | '^' | '>'));
    if cs.len() >= 2 && is_align(cs.get(1)) {
        if cs[0] == '{' || cs[0] == '}' {
            return Err("a fill cannot be `{` or `}` (as in Rust)".into());
        }
        sp.fill = cs[0];
        sp.align = Some(cs[1]);
        i = 2;
    } else if is_align(cs.first()) {
        sp.align = Some(cs[0]);
        i = 1;
    }
    match cs.get(i) {
        Some('+') => {
            sp.plus = true;
            i += 1;
        }
        Some('-') => {
            sp.minus = true;
            i += 1;
        }
        _ => {}
    }
    if cs.get(i) == Some(&'#') {
        sp.alt = true;
        i += 1;
    }
    if cs.get(i) == Some(&'0') && cs.get(i + 1) != Some(&'$') {
        sp.zero = true;
        i += 1;
    }
    let count = |i: &mut usize, what: &str| -> Result<Option<Count>, String> {
        let start = *i;
        if cs.get(*i).is_some_and(|c| c.is_ascii_digit()) {
            while cs.get(*i).is_some_and(|c| c.is_ascii_digit()) {
                *i += 1;
            }
            let digits: String = cs[start..*i].iter().collect();
            let n: usize = digits.parse().unwrap_or(usize::MAX);
            if cs.get(*i) == Some(&'$') {
                *i += 1;
                return Ok(Some(Count::Index(n)));
            }
            if n > MAX_COUNT {
                return Err(format!(
                    "a {what} in a format text is at most 65535 (as in Rust), not `{digits}`"
                ));
            }
            return Ok(Some(Count::Lit(n)));
        }
        if cs.get(*i).is_some_and(|c| is_ident_start(*c)) {
            let mut j = *i;
            while cs.get(j).is_some_and(|c| is_ident(*c)) {
                j += 1;
            }
            if cs.get(j) == Some(&'$') {
                let name: String = cs[start..j].iter().collect();
                *i = j + 1;
                return Ok(Some(Count::Name(name)));
            }
        }
        Ok(None)
    };
    sp.width = count(&mut i, "width")?;
    if cs.get(i) == Some(&'.') {
        i += 1;
        if cs.get(i) == Some(&'*') {
            i += 1;
            sp.precision = Some(Count::Star);
        } else {
            match count(&mut i, "precision")? {
                Some(c) => sp.precision = Some(c),
                None => {
                    return Err(
                        "a `.` in a spec is followed by the precision: digits, `n$` or `*`".into(),
                    )
                }
            }
        }
    }
    let rest: String = cs[i..].iter().collect();
    sp.kind = match rest.as_str() {
        "" => Kind::Display,
        "?" => Kind::Debug,
        "x?" => Kind::DebugLowerHex,
        "X?" => Kind::DebugUpperHex,
        "x" => Kind::LowerHex,
        "X" => Kind::UpperHex,
        "o" => Kind::Octal,
        "b" => Kind::Binary,
        "e" => Kind::LowerExp,
        "E" => Kind::UpperExp,
        _ => {
            return Err(format!(
                "`{s}` is not a spec Rust knows: it is `[[fill]align][+][#][0][width][.precision][kind]`, \
                 the kind one of `?` `x` `X` `o` `b` `e` `E` `x?` `X?`, or none"
            ))
        }
    };
    Ok(sp)
}

/// One piece of a format text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    /// Text written as it is (`{{` and `}}` already read as `{` and `}`).
    Lit(String),
    /// A hole: `{}`, `{1}`, `{:spec}`, `{1:spec}`. `arg` is the position written, if any.
    Hole { arg: Option<usize>, spec: Spec },
}

/// Reads a format text into its pieces, as Rust's `format!` does. Names of values (`{x}`)
/// are refused: `format` has its values in `with`.
pub fn split(text: &str) -> Result<Vec<Piece>, String> {
    let cs: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut lit = String::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if (c == '{' || c == '}') && cs.get(i + 1) == Some(&c) {
            lit.push(c);
            i += 2;
            continue;
        }
        if c == '}' {
            return Err(
                "a `}` in the format text that closes no hole: write `}}` for the brace".into(),
            );
        }
        if c != '{' {
            lit.push(c);
            i += 1;
            continue;
        }
        let Some(end) = cs[i..].iter().position(|x| *x == '}') else {
            return Err("a `{` in the format text is not closed: write `{{` for the brace".into());
        };
        let inner: String = cs[i + 1..i + end].iter().collect();
        i += end + 1;
        let (pos, spec) = match inner.split_once(':') {
            Some((p, s)) => (p.trim(), s),
            None => (inner.trim(), ""),
        };
        let arg = if pos.is_empty() {
            None
        } else {
            match pos.parse::<usize>() {
                Ok(n) => Some(n),
                Err(_) => return Err("a hole is `{}`, `{n}` or `{:spec}`".into()),
            }
        };
        let spec = parse_spec(spec)?;
        if !lit.is_empty() {
            out.push(Piece::Lit(std::mem::take(&mut lit)));
        }
        out.push(Piece::Hole { arg, spec });
    }
    if !lit.is_empty() {
        out.push(Piece::Lit(lit));
    }
    Ok(out)
}

/// A text written so that a format text reads it back as itself: `{` as `{{`, `}` as `}}`.
pub fn escape(s: &str) -> String {
    s.replace('{', "{{").replace('}', "}}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specs_read_and_write_back() {
        for s in [
            "", "?", "#?", "x?", "X?", "+05", "*^9.3", ">+08.2", "#010x", "#b", "e", ".1e", "E",
            "<5", "-", ">1$", ".2$", ">w$.p$", ".*", "0$", "05.1",
        ] {
            let sp = parse_spec(s).unwrap_or_else(|e| panic!("{s:?}: {e}"));
            assert_eq!(sp.to_string(), s, "{s:?} as {sp:?}");
        }
        let sp = parse_spec("0$").unwrap();
        assert_eq!(sp.width, Some(Count::Index(0)));
        assert!(!sp.zero);
        assert!(parse_spec("q").is_err());
        assert!(parse_spec("5.").is_err());
        assert!(parse_spec("70000").is_err());
        assert!(parse_spec("{<5").is_err());
    }

    #[test]
    fn texts_split() {
        let p = split("a {{ {} {1:>3} }}").unwrap();
        assert_eq!(p.len(), 5);
        assert_eq!(p[0], Piece::Lit("a { ".into()));
        assert!(split("{").is_err());
        assert!(split("}").is_err());
        assert!(split("{x}").is_err());
    }
}
