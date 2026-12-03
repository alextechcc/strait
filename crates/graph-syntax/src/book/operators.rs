//! The operators as this parser reads them: which text is an operator where, how tightly
//! each binds (`rank`, higher binds tighter) and which way a chain of one rank groups. The
//! parser climbs by these tables (`Parser::climb`), and reads each symbol as the longest
//! text of `SYMBOLS` its characters spell.
//!
//! The prelude states the same tables as data (`operators` in `graphlang.graph`; the book's
//! Operators page); a test of the compiler
//! (`operators_agree_with_the_parser`) checks the two entry for entry, both ways, until the
//! parser is written in the language and reads the prelude's tables itself (decided
//! 2026-11-25, DESIGN_TYPES §7).

/// Which way a chain of operators of one rank groups.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Associativity {
    /// `a - b - c` is `(a - b) - c`; a postfix operator repeats, `a.b.c`.
    Left,
    /// A prefix operator stands before another of its rank: `not not a`, `- -x`.
    Right,
    /// Not repeated: `a..b..c` is refused, as is `> > 0`.
    Non,
}

impl Associativity {
    /// The prelude's name for it.
    pub fn name(self) -> &'static str {
        match self {
            Associativity::Left => "LeftAssociative",
            Associativity::Right => "RightAssociative",
            Associativity::Non => "NonAssociative",
        }
    }
}

/// How one operator is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fixity {
    /// The operator's text, a symbol of `SYMBOLS` or a word.
    pub text: &'static str,
    /// The field of the values it is given that it reads (`+` reads `add`), `None` where it
    /// reads none.
    pub field: Option<&'static str>,
    /// How tightly it binds: higher binds tighter.
    pub rank: u8,
    /// Which way a chain of one rank groups.
    pub associativity: Associativity,
}

const fn op(text: &'static str, field: Option<&'static str>, rank: u8, associativity: Associativity) -> Fixity {
    Fixity { text, field, rank, associativity }
}

use Associativity::{Left, Non, Right};

/// The operators written between two values, loosest first.
pub const BINARY: &[Fixity] = &[
    op(":", Some("both"), 1, Left),
    op("|", Some("either"), 2, Left),
    op("or", Some("or"), 4, Left),
    op("and", None, 5, Left),
    op("==", Some("eq"), 7, Left),
    op("!=", Some("eq"), 7, Left),
    op("<", Some("cmp"), 7, Left),
    op("<=", Some("cmp"), 7, Left),
    op(">", Some("cmp"), 7, Left),
    op(">=", Some("cmp"), 7, Left),
    op("is", None, 7, Left),
    op("..", None, 8, Non),
    op("..=", None, 8, Non),
    op("+", Some("add"), 9, Left),
    op("-", Some("sub"), 9, Left),
    op("*", Some("mul"), 10, Left),
    op("/", Some("div"), 10, Left),
    op("%", Some("rem"), 10, Left),
];

/// The operators written before a value. A right-associative one reads its operand at its
/// own rank (`not not a`, `- -x`); a non-associative one reads it one rank tighter, so a
/// bound's operand is a range (`in 0..=9`) and `> > 0` is refused.
pub const PREFIX: &[Fixity] = &[
    op("not", None, 6, Right),
    op("==", Some("eq"), 7, Non),
    op("!=", Some("eq"), 7, Non),
    op("<", Some("cmp"), 7, Non),
    op("<=", Some("cmp"), 7, Non),
    op(">", Some("cmp"), 7, Non),
    op(">=", Some("cmp"), 7, Non),
    op("in", None, 7, Non),
    op("-", Some("neg"), 11, Right),
];

/// The operators written after a value: a range with no end (`1..`), a field read (`a.b`)
/// and a member read (`xs[i]`, closed as `SURROUND` says).
pub const POSTFIX: &[Fixity] = &[
    op("..", None, 8, Non),
    op(".", None, 12, Left),
    op("[", None, 12, Left),
];

/// The brackets: what opens, and what closes it. `( )` only groups, `[ ]` writes a list and
/// `{ }` a struct.
pub const SURROUND: &[(&str, &str)] = &[("(", ")"), ("[", "]"), ("{", "}")];

/// Every symbol the parser reads, each as one token: where characters could be read as
/// several, the longest symbol here is meant (`<=` is not `<` then `=`). Besides the
/// operators and brackets, the fixed punctuation (`;` `,` `=>` `=` `^`), and the symbols
/// the language has no place for, kept here so that each is read whole and refused with
/// what to write instead (`&`, `&&`, `||`, `->`, `+=` …, `<<`, `>>`, `::`).
pub const SYMBOLS: &[&str] = &[
    // operators
    ":", "|", "==", "!=", "<", "<=", ">", ">=", "..", "..=", "+", "-", "*", "/", "%", ".",
    // brackets
    "(", ")", "[", "]", "{", "}",
    // punctuation
    ";", ",", "=>", "=", "^",
    // read whole only to be refused
    "&", "&&", "||", "??", "->", "+=", "-=", "*=", "/=", "%=", "<<", ">>", "::",
];

/// The entry of `table` for `text`.
pub fn find(table: &'static [Fixity], text: &str) -> Option<&'static Fixity> {
    table.iter().find(|f| f.text == text)
}

/// The rank of the binary operator `text` (one of `BINARY`).
pub fn rank(text: &str) -> u8 {
    match find(BINARY, text) {
        Some(f) => f.rank,
        None => panic!("`{text}` is not a binary operator"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each table names an operator once, and every symbol an operator is written with is
    /// a symbol.
    #[test]
    fn tables_are_consistent() {
        for table in [BINARY, PREFIX, POSTFIX] {
            for (i, f) in table.iter().enumerate() {
                assert!(table[..i].iter().all(|g| g.text != f.text), "`{}` twice", f.text);
                let word = f.text.chars().all(|c| c.is_ascii_alphabetic());
                assert!(word || SYMBOLS.contains(&f.text), "`{}` is not a symbol", f.text);
            }
        }
        for (open, close) in SURROUND {
            assert!(SYMBOLS.contains(open) && SYMBOLS.contains(close));
        }
        for (i, s) in SYMBOLS.iter().enumerate() {
            assert!(!SYMBOLS[..i].contains(s), "`{s}` twice");
        }
    }
}

/// The members every struct has (`self`, `entries`), as the prelude gives them (`(s: {}).self:
/// s;`, its `every_struct`; OPEN_QUESTIONS 149 and 150). The parser writes a text with holes as braces
/// (`Template: { template: …, values: […] }`), which have these members as any braces do; a
/// hole is no struct, so such a name in it is written with one `^` more (`parse/holes.rs`),
/// as the braces' own `template` and `values` are. A test of the compiler
/// (`every_struct_agrees_with_the_parser`) checks it against the prelude's `every_struct`.
pub const EVERY_STRUCT: &[&str] = &["entries", "self"];
