//! What the library's provided part does with texts and values as the program runs (book
//! section 10): the number a text spells, and a value written as the language writes it.

use alloc::format;
use alloc::string::String;

/// `text.float`: the `Float64` the text spells, or `None` for `NotANumber`. The text is the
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

fn float_text(f: f64, suffix: &str) -> String {
    if f.is_nan() {
        return format!("(0.{suffix} / 0.{suffix})");
    }
    if f.is_infinite() {
        return if f > 0.0 {
            format!("(1.{suffix} / 0.{suffix})")
        } else {
            format!("(-1.{suffix} / 0.{suffix})")
        };
    }
    format!("{f}.{suffix}")
}

/// A `Float64` as the language writes it: `2.5.float`.
pub fn repr_f64(f: f64) -> String {
    float_text(f, "float")
}

/// A `Float32` as the language writes it: `2.5.float32`.
pub fn repr_f32(f: f32) -> String {
    if f.is_nan() || f.is_infinite() {
        float_text(f as f64, "float32")
    } else {
        format!("{f}.float32")
    }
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
