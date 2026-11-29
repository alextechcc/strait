//! Target for a text read as a number, with what goes wrong given back as data (the web
//! REPL's `error_sets` example, `crates/graph-web/examples/error_sets.graph`; CLAUDE.md,
//! "Inputs from Rust": the export takes any text and decides in the language what a malformed
//! one means). The program is `PROGRAM` below.
//!
//! - **The result is one `enum`**, named for the field as `one`'s `x` is (`OneX`): a variant
//!   for the port (`UInt16(u16)`) and one per error struct the result can be. `Timeout`,
//!   `AccessDenied` and the `ErrorSet` that names them are in the program but no value Rust
//!   reads is one, so they are not written; nor is a second `enum` of the errors to convert
//!   from.
//! - **An error struct is a struct of the fields it does not know**; what every value of it
//!   has (`kind`, `minimum`, `maximum`) is an associated `const`. `EmptyInput`'s one value is
//!   known whole, a `const` whose text is borrowed.
//! - **`.int` is `str::parse::<i64>`**, which is what the library's `int` does
//!   (`graph_std::text::parse_int`), and `port_: UInt16` is `u16::try_from`: a number that is
//!   no `u16` is the `OutOfRange` arm, and the `Int64` it holds is the number itself. The
//!   `match text { "" => … }` comes first, as written: `"".parse()` would fail as
//!   `NotInteger`.
//! - The result has a cell (a parse is a walk of the text, and `NotInteger` holds a copy of
//!   it) and is lent. Nothing else is kept: the parse is not a step of its own.

// The re-exports are the public API; in this test crate nothing outside the file uses them.
#![allow(unused_imports)]

use std::borrow::Cow;

/// The program this is the target of.
pub const PROGRAM: &str = r#"Error: { kind: Str };
EmptyInput: Error: { kind: "empty", expected: Str };
NotInteger: Error: { kind: "not_integer", text: Str };
OutOfRange: Error: { kind: "out_of_range", number: Int64, minimum: 0, maximum: 65535 };
Timeout:      Error: { kind: "timeout", service: Str };
AccessDenied: Error: { kind: "denied", resource: Str };
ErrorSet: EmptyInput | NotInteger | OutOfRange | Timeout | AccessDenied;
parse_port: {
    text: Str,
    value: match text {
        "" => EmptyInput: { expected: "a port number" },
        input_ => match input_.int {
            port_: UInt16 => port_,
            NotANumber    => NotInteger: { text: input_ },
            outside_      => OutOfRange: { number: outside_ },
        },
    },
};
port_text: Str;
PortParser: { port_text, result: (parse_port: { text: port_text }).value };
PortParser.build.visible: true;
"#;

/// `EmptyInput: Error: { kind: "empty", expected: Str }`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EmptyInput {
    pub expected: Cow<'static, str>,
}
impl EmptyInput {
    /// `kind`, the same for every `EmptyInput`.
    pub const KIND: &'static str = "empty";
}

/// `NotInteger: Error: { kind: "not_integer", text: Str }`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct NotInteger {
    pub text: Cow<'static, str>,
}
impl NotInteger {
    /// `kind`, the same for every `NotInteger`.
    pub const KIND: &'static str = "not_integer";
}

/// `OutOfRange: Error: { kind: "out_of_range", number: Int64, minimum: 0, maximum: 65535 }`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct OutOfRange {
    pub number: i64,
}
impl OutOfRange {
    /// `kind`, the same for every `OutOfRange`.
    pub const KIND: &'static str = "out_of_range";
    /// `minimum`, the same for every `OutOfRange`.
    pub const MINIMUM: i32 = 0;
    /// `maximum`, the same for every `OutOfRange`.
    pub const MAXIMUM: i32 = 65535;
}

pub use port_parser::{PortParser, PortParserInputs, PortParserOutputs, PortParserResult};

mod port_parser {
    use super::{Cow, EmptyInput, NotInteger, OutOfRange};
    use core::cell::OnceCell;
    use core::convert::Infallible;

    /// `parse_port`'s `value`: the port, or what was wrong with the text.
    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub enum PortParserResult {
        UInt16(u16),
        EmptyInput(EmptyInput),
        NotInteger(NotInteger),
        OutOfRange(OutOfRange),
    }

    /// `EmptyInput: { expected: "a port number" }`.
    const EMPTY_INPUT: EmptyInput = EmptyInput { expected: Cow::Borrowed("a port number") };

    #[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
    pub struct PortParserInputs {
        pub port_text: String,
    }

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct PortParserOutputs {
        pub result: PortParserResult,
    }

    #[derive(Clone, Debug)]
    pub struct PortParser {
        inputs: PortParserInputs,
        result: OnceCell<PortParserResult>,
    }

    impl PortParser {
        #[must_use]
        pub const fn new(inputs: PortParserInputs) -> Self {
            Self { inputs, result: OnceCell::new() }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &PortParserInputs {
            &self.inputs
        }

        /// Changes the inputs at once: a new text forgets the result.
        pub fn update(&mut self, f: impl FnOnce(&mut PortParserInputs)) {
            let old = self.inputs.clone();
            f(&mut self.inputs);
            if old.port_text != self.inputs.port_text {
                self.result.take();
            }
        }

        /// The port the text spells, or what is wrong with it.
        pub fn result(&self) -> &PortParserResult {
            self.result.get_or_init(|| {
                let text = &self.inputs.port_text;
                if text.is_empty() {
                    return PortParserResult::EmptyInput(EMPTY_INPUT);
                }
                match text.parse::<i64>() {
                    Ok(n) => match u16::try_from(n) {
                        Ok(port) => PortParserResult::UInt16(port),
                        Err(_) => PortParserResult::OutOfRange(OutOfRange { number: n }),
                    },
                    Err(_) => PortParserResult::NotInteger(NotInteger { text: Cow::Owned(text.clone()) }),
                }
            })
        }

        /// `update(|i| i.port_text = v)`.
        pub fn set_port_text(&mut self, v: impl Into<String>) {
            let v = v.into();
            self.update(|i| i.port_text = v);
        }

        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(&self) -> PortParserOutputs {
            PortParserOutputs { result: self.result().clone() }
        }
    }
    graph_runtime::impl_graph!(PortParser, PortParserInputs, PortParserOutputs, Infallible, ok, cells [result]);
}

// ---------------------------------------------------------------- the scenarios

#[cfg(test)]
mod scenarios {
    use super::*;

    /// The result as the language writes it (a struct's fields in the order of their names).
    fn shown(r: &PortParserResult) -> String {
        match r {
            PortParserResult::UInt16(p) => p.to_string(),
            PortParserResult::EmptyInput(e) => {
                format!("{{ expected: {:?}, kind: {:?} }}", e.expected, EmptyInput::KIND)
            }
            PortParserResult::NotInteger(e) => format!("{{ kind: {:?}, text: {:?} }}", NotInteger::KIND, e.text),
            PortParserResult::OutOfRange(e) => format!(
                "{{ kind: {:?}, maximum: {}, minimum: {}, number: {} }}",
                OutOfRange::KIND,
                OutOfRange::MAXIMUM,
                OutOfRange::MINIMUM,
                e.number
            ),
        }
    }

    fn evaluated(text: &str) -> String {
        let src = format!("{PROGRAM}port_text: {text:?};\n");
        let p = graph_compiler::Source::text(&src).evaluate().unwrap_or_else(|e| panic!("{text:?}: {e}"));
        p.show("PortParser.result").unwrap_or_else(|e| panic!("{text:?}: {e}"))
    }

    /// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
    mod slow {
        use super::*;

        /// The Rust and the evaluator agree on every text: a port, or the error, field by field.
        #[test]
        #[ignore = "slow: the full tier"]
        fn the_target_and_the_evaluator_agree() {
            let mut g = PortParser::new(PortParserInputs::default());
            for text in [
                "8080",
                "",
                "hello",
                "70000",
                "-1",
                "0",
                "65535",
                "65536",
                "+80",
                " 80",
                "080",
                "8_080",
                "1.5",
                "99999999999999999999",
                "-9223372036854775808",
                "9223372036854775807",
            ] {
                g.set_port_text(text);
                assert_eq!(shown(g.result()), evaluated(text), "{text:?}");
            }
        }
    }

    #[test]
    fn the_result_is_kept_until_the_text_changes() {
        let mut g = PortParser::new(PortParserInputs { port_text: "443".into() });
        assert_eq!(g.result(), &PortParserResult::UInt16(443));
        g.update(|_| {});
        assert_eq!(g.to_outputs().result, PortParserResult::UInt16(443));
        g.set_port_text("");
        assert_eq!(g.result(), &PortParserResult::EmptyInput(EmptyInput { expected: "a port number".into() }));
        g.set_port_text("x");
        assert_eq!(g.result(), &PortParserResult::NotInteger(NotInteger { text: "x".into() }));
    }
}
