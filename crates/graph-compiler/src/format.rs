//! `format(text, inputs...)`: Rust's `format!` as a prelude function.
//!
//! The format text must be known. Each input that is known is rendered by the compiler;
//! the others are left as holes in a Rust `format!` that runs when the graph settles.
//! Both go through Rust's own formatting of floats, integers and text, so a value prints
//! the same whichever side it was known on.

use crate::cx::*;
use crate::graph::Repr;
use crate::value::*;
use num_traits::{Signed, Zero};
use proc_macro2::Span;
use std::rc::Rc;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spec {
    pub fill: Option<(char, char)>,
    pub plus: bool,
    pub zero: bool,
    pub width: usize,
    pub precision: Option<usize>,
    /// `{:?}`: the value as `show` gives it.
    pub debug: bool,
}

#[derive(Debug, PartialEq)]
pub enum Piece {
    Text(String),
    Hole(usize, Spec),
}

impl Spec {
    /// The same placeholder, as Rust writes it.
    fn rust(&self) -> String {
        let mut s = String::from("{:");
        if let Some((f, a)) = self.fill {
            s.push(f);
            s.push(a);
        }
        if self.plus {
            s.push('+');
        }
        if self.zero {
            s.push('0');
        }
        if self.width > 0 {
            s += &self.width.to_string();
        }
        if let Some(p) = self.precision {
            s += &format!(".{p}");
        }
        s.push('}');
        s
    }

    fn pad(&self, body: String, numeric: bool) -> String {
        let n = body.chars().count();
        if n >= self.width {
            return body;
        }
        let gap = self.width - n;
        if numeric && self.zero {
            let (sign, digits) = match body.strip_prefix(['+', '-']) {
                Some(d) => (&body[..1], d),
                None => ("", body.as_str()),
            };
            return format!("{sign}{}{digits}", "0".repeat(gap));
        }
        let (fill, align) = self.fill.unwrap_or((' ', if numeric { '>' } else { '<' }));
        let (l, r) = match align {
            '<' => (0, gap),
            '>' => (gap, 0),
            _ => (gap / 2, gap - gap / 2),
        };
        format!("{}{body}{}", fill.to_string().repeat(l), fill.to_string().repeat(r))
    }

    fn text(&self, s: &str) -> String {
        let body: String = match self.precision {
            Some(p) => s.chars().take(p).collect(),
            None => s.to_string(),
        };
        self.pad(body, false)
    }

    fn float(&self, x: f64, single: bool) -> String {
        let body = match (self.plus, self.precision, single) {
            (false, None, false) => format!("{x}"),
            (true, None, false) => format!("{x:+}"),
            (false, Some(p), false) => format!("{x:.p$}"),
            (true, Some(p), false) => format!("{x:+.p$}"),
            (false, None, true) => format!("{}", x as f32),
            (true, None, true) => format!("{:+}", x as f32),
            (false, Some(p), true) => format!("{:.p$}", x as f32),
            (true, Some(p), true) => format!("{:+.p$}", x as f32),
        };
        self.pad(body, true)
    }

    /// An exact number. A whole one prints as Rust prints an integer (the precision is
    /// ignored); another prints as its exact decimal, or rounded half to even at the
    /// precision asked for.
    fn exact(&self, r: &Rat) -> Result<String, String> {
        let mut body = if is_whole(r) {
            r.numer().abs().to_string()
        } else {
            decimal(&r.abs(), self.precision).ok_or_else(|| format!("`{}` has no finite decimal form; give a precision, as in `{{:.3}}`, or convert it with `to_float64`", Value::Num(r.clone())))?
        };
        if r.is_negative() {
            body.insert(0, '-');
        } else if self.plus {
            body.insert(0, '+');
        }
        Ok(self.pad(body, true))
    }
}

/// A non-negative exact number in decimal: exactly, or rounded to `precision` places.
fn decimal(r: &Rat, precision: Option<usize>) -> Option<String> {
    use num_bigint::BigInt;
    let ten = BigInt::from(10);
    let places = match precision {
        Some(p) => p,
        None => {
            // the number of places a terminating decimal needs
            let (mut d, mut twos, mut fives) = (r.denom().clone(), 0usize, 0usize);
            while (&d % 2u8).is_zero() {
                d /= 2u8;
                twos += 1;
            }
            while (&d % 5u8).is_zero() {
                d /= 5u8;
                fives += 1;
            }
            if d != BigInt::from(1) {
                return None;
            }
            twos.max(fives)
        }
    };
    let scale = num_traits::pow(ten.clone(), places);
    let scaled = r * Rat::from_integer(scale.clone());
    let mut n = scaled.floor().to_integer();
    let rem = scaled - Rat::from_integer(n.clone());
    let half = Rat::new(BigInt::from(1), BigInt::from(2));
    if rem > half || (rem == half && (&n % 2u8) != BigInt::from(0)) {
        n += 1;
    }
    let (int, frac) = (&n / &scale, &n % &scale);
    Some(if places == 0 { int.to_string() } else { format!("{int}.{:0>places$}", frac.to_string()) })
}

pub fn parse(s: &str) -> Result<Vec<Piece>, String> {
    let (mut out, mut text, mut next) = (Vec::new(), String::new(), 0usize);
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '{' if it.peek() == Some(&'{') => {
                it.next();
                text.push('{')
            }
            '}' if it.peek() == Some(&'}') => {
                it.next();
                text.push('}')
            }
            '}' => return Err("a lone `}`; write `}}` for a brace".into()),
            '{' => {
                let mut inner = String::new();
                loop {
                    match it.next() {
                        Some('}') => break,
                        Some(c) => inner.push(c),
                        None => return Err("a `{` without its `}`; write `{{` for a brace".into()),
                    }
                }
                let (pos, spec) = inner.split_once(':').unwrap_or((&inner, ""));
                let index = if pos.is_empty() {
                    next += 1;
                    next - 1
                } else {
                    pos.parse().map_err(|_| format!("`{{{pos}}}`: inputs are given by position, as `{{}}` or `{{0}}`"))?
                };
                if !text.is_empty() {
                    out.push(Piece::Text(std::mem::take(&mut text)));
                }
                out.push(Piece::Hole(index, parse_spec(spec)?));
            }
            c => text.push(c),
        }
    }
    if !text.is_empty() {
        out.push(Piece::Text(text));
    }
    Ok(out)
}

fn parse_spec(s: &str) -> Result<Spec, String> {
    if s == "?" {
        return Ok(Spec { debug: true, ..Spec::default() });
    }
    let cs: Vec<char> = s.chars().collect();
    let (mut spec, mut i) = (Spec::default(), 0);
    let is_align = |c: Option<&char>| matches!(c, Some('<' | '>' | '^'));
    if is_align(cs.get(1)) {
        spec.fill = Some((cs[0], cs[1]));
        i = 2;
    } else if is_align(cs.first()) {
        spec.fill = Some((' ', cs[0]));
        i = 1;
    }
    if cs.get(i) == Some(&'+') {
        spec.plus = true;
        i += 1;
    }
    if cs.get(i) == Some(&'0') {
        spec.zero = true;
        i += 1;
    }
    let number = |i: &mut usize| -> Option<usize> {
        let start = *i;
        while cs.get(*i).is_some_and(|c| c.is_ascii_digit()) {
            *i += 1;
        }
        cs[start..*i].iter().collect::<String>().parse().ok()
    };
    spec.width = number(&mut i).unwrap_or(0);
    if cs.get(i) == Some(&'.') {
        i += 1;
        spec.precision = Some(number(&mut i).ok_or("a precision needs digits after the `.`")?);
    }
    if i != cs.len() {
        return Err(format!("`{s}`: supported are fill and alignment, `+`, `0`, a width and a precision"));
    }
    Ok(spec)
}

impl Cx {
    fn format_scalar(&mut self, a: &AV, span: Span) -> bool {
        match a {
            AV::Known(v) => matches!(v, Value::Str(_) | Value::F64(_) | Value::F32(_) | Value::Num(_)) || self.as_bool(v).is_some(),
            AV::Res(_, d) => matches!(self.repr_of(d, span), Ok(Repr::Int(_) | Repr::F64 | Repr::F32 | Repr::Bool | Repr::Str)),
            _ => false,
        }
    }

    pub(crate) fn format(&mut self, args: Vec<AV>, span: Span) -> R<AV> {
        let bad = |msg: String| err("E-FORMAT", span, msg);
        let Some(AV::Known(Value::Str(text))) = args.first() else {
            return bad("the format text, the first input of `format`, must be known when the program is compiled".into());
        };
        let pieces = match parse(text) {
            Ok(p) => p,
            Err(m) => return bad(m),
        };
        let inputs = &args[1..];
        for (i, _) in inputs.iter().enumerate() {
            if !pieces.iter().any(|p| matches!(p, Piece::Hole(j, _) if *j == i)) {
                return bad(format!("input {i} is not used by the format text"));
            }
        }
        // literal text for Rust, with a hole per input that is not known
        let (mut lit, mut holes, mut known) = (String::new(), Vec::new(), String::new());
        for p in &pieces {
            let rendered = match p {
                Piece::Text(t) => t.clone(),
                Piece::Hole(i, spec) => {
                    let Some(a) = inputs.get(*i) else {
                        return bad(format!("the format text uses input {i}, and {} follow it", inputs.len()));
                    };
                    // `{:?}` shows any value; `{}` takes text, numbers and `Bool`, and a
                    // value whose tag or type defines `:show`
                    let shown;
                    let plain = Spec::default();
                    let (a, spec) = if spec.debug {
                        shown = self.apply(&AV::Known(crate::prelude::show_behaviour()), a.clone(), span, None)?;
                        (&shown, &plain)
                    } else if !self.format_scalar(a, span) {
                        match self.tag_impl(a, "show", span)? {
                            Some(f) => {
                                shown = self.apply(&AV::Known(f), a.clone(), span, None)?;
                                (&shown, spec)
                            }
                            None => (a, spec),
                        }
                    } else {
                        (a, spec)
                    };
                    match a {
                        AV::Known(Value::Str(s)) => spec.text(s),
                        AV::Known(Value::F64(x)) => spec.float(*x, false),
                        AV::Known(Value::F32(x)) => spec.float(*x as f64, true),
                        AV::Known(Value::Num(r)) => match spec.exact(r) {
                            Ok(s) => s,
                            Err(m) => return bad(m),
                        },
                        AV::Known(v) if self.as_bool(v).is_some() => spec.text(if self.as_bool(v) == Some(true) { "true" } else { "false" }),
                        AV::Known(v) => return bad(format!("`{v}` has no text form for `{{}}`; use `{{:?}}`, or define `:show` for it")),
                        other => {
                            let t = self.materialize(other, span)?;
                            let d = self.term_desc[t as usize].clone();
                            match self.repr_of(&d, span)? {
                                Repr::Int(_) | Repr::F64 | Repr::F32 | Repr::Bool | Repr::Str => {}
                                _ => return bad(format!("input {i} has no text form for `{{}}`; use `{{:?}}`, or define `:show` for it")),
                            }
                            holes.push(t);
                            lit += &spec.rust();
                            continue;
                        }
                    }
                }
            };
            known += &rendered;
            lit += &rendered.replace('{', "{{").replace('}', "}}");
        }
        if holes.is_empty() {
            return Ok(AV::Known(Value::str(&known)));
        }
        let d = Rc::new(Desc::Str);
        let mut children = vec![self.const_term(Value::str(&lit))];
        children.extend(holes);
        let r = self.term(Term::Prim(Op::Format, children), d.clone());
        Ok(AV::Res(r, d))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(s: &str) -> Spec {
        parse_spec(s).unwrap()
    }

    #[test]
    fn rendering_agrees_with_rust() {
        assert_eq!(spec(">8.2").float(3.14159, false), format!("{:>8.2}", 3.14159));
        assert_eq!(spec("+08.1").float(2.55, false), format!("{:+08.1}", 2.55));
        assert_eq!(spec("").float(90.0, false), format!("{}", 90.0));
        assert_eq!(spec("*^9").text("km"), format!("{:*^9}", "km"));
        assert_eq!(spec("6.2").text("kilometer"), format!("{:6.2}", "kilometer"));
        assert_eq!(spec("05").exact(&rat(-42)).unwrap(), format!("{:05}", -42));
        assert_eq!(spec(".3").exact(&rat(7)).unwrap(), format!("{:.3}", 7));
        assert_eq!(spec("").rust(), "{:}");
        assert_eq!(spec("_>+09.3").rust(), "{:_>+09.3}");
    }

    #[test]
    fn exact_numbers() {
        let r = |n: i64, d: i64| Rat::new(n.into(), d.into());
        assert_eq!(spec("").exact(&r(1609344, 1000)).unwrap(), "1609.344");
        assert_eq!(spec("").exact(&r(-1, 8)).unwrap(), "-0.125");
        assert!(spec("").exact(&r(5, 18)).is_err());
        assert_eq!(spec(".3").exact(&r(5, 18)).unwrap(), "0.278");
        assert_eq!(spec(".0").exact(&r(5, 2)).unwrap(), "2");
        assert_eq!(spec(".0").exact(&r(7, 2)).unwrap(), "4");
    }

    #[test]
    fn parsing() {
        assert_eq!(parse("a{{b}}").unwrap(), vec![Piece::Text("a{b}".into())]);
        assert_eq!(parse("{} {0:.1}").unwrap(), vec![Piece::Hole(0, Spec::default()), Piece::Text(" ".into()), Piece::Hole(0, spec(".1"))]);
        assert!(parse("{name}").is_err() && parse("{:x}").is_err() && parse("{").is_err() && parse("}").is_err());
    }
}
