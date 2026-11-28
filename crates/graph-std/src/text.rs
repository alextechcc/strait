//! What the library's provided part does with texts and values as the program runs (book
//! section 10): the number a text spells, and a value written as the language writes it.

use alloc::format;
use alloc::string::String;

/// `text.f64`: the `F64` the text spells, or `None` for `NotANumber`. The text is the
/// number and nothing else (no spaces around it), as Rust's `str::parse` reads it; the
/// compiler reads known texts with this same code (graph-compiler depends on this crate).
pub fn parse_float(s: &str) -> Option<f64> {
    s.parse::<f64>().ok()
}

/// `text.int`: the whole number the text spells, within 64 bits, or `None` for
/// `NotANumber`: an optional sign and digits, nothing else (no spaces, no `_`), as Rust's
/// `str::parse` reads it; the compiler reads known texts with this same code.
pub fn parse_int(s: &str) -> Option<i64> {
    s.parse::<i64>().ok()
}

/// A float as its `repr` (the prelude's `F64` and `F32`) writes it: the shortest decimal that
/// reads back, then the suffix; the values that are not numbers spelt out.
fn float_text(f: f64, kind: &str, shown: String, suffix: &str) -> String {
    if f.is_nan() {
        return format!("({kind}: {{ holds: NotANumber }})");
    }
    if f.is_infinite() {
        let which = if f > 0.0 { "Infinity" } else { "MinusInfinity" };
        return format!("({kind}: {{ holds: {which} }})");
    }
    // `-0f64` would be the literal `-0`, which is 0
    if f == 0.0 && f.is_sign_negative() {
        return format!("-(0{suffix})");
    }
    format!("{shown}{suffix}")
}

/// An `F64` as the language writes it: `2.5f64`.
pub fn repr_f64(f: f64) -> String {
    float_text(f, "F64", format!("{f}"), "f64")
}

/// An `F32` as the language writes it: `2.5f32`.
pub fn repr_f32(f: f32) -> String {
    float_text(f as f64, "F32", format!("{f}"), "f32")
}

/// A whole number as the language writes it.
pub fn repr_int(n: i64) -> String {
    format!("{n}")
}

/// A Bool as the language writes it.
pub fn repr_bool(b: bool) -> String {
    format!("{b}")
}

/// A text as the language writes it: in double quotes.
pub fn repr_str(s: &str) -> String {
    format!("{s:?}")
}

/// A text with some of its characters each written as a text, in one pass: what a chain of
/// `replace`s of single characters gives (`"&"` to `"&amp;"`, then `"<"` to `"&lt;"`, …), when
/// no later character occurs in an earlier replacement. Written straight into its output.
pub struct CharMap<'a>(pub &'a str, pub &'static [(char, &'static str)]);

impl core::fmt::Display for CharMap<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let mut start = 0;
        for (i, c) in self.0.char_indices() {
            if let Some((_, with)) = self.1.iter().find(|p| p.0 == c) {
                f.write_str(&self.0[start..i])?;
                f.write_str(with)?;
                start = i + c.len_utf8();
            }
        }
        f.write_str(&self.0[start..])
    }
}
