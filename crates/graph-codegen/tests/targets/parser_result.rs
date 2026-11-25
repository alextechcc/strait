//! Hand-written target: a scalar success and error records share one ordinary Rust enum.
//! Constants such as `kind`, `minimum`, and `maximum` are not stored in every error.
use std::cell::OnceCell;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmptyInput {
    pub expected: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotInteger {
    pub text: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutOfRange {
    pub number: i64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PortParserResult {
    UInt16(u16),
    EmptyInput(EmptyInput),
    NotInteger(NotInteger),
    OutOfRange(OutOfRange),
}
pub struct PortParser {
    port_text: String,
    result: OnceCell<PortParserResult>,
}
impl PortParser {
    pub fn new(port_text: String) -> Self {
        Self { port_text, result: OnceCell::new() }
    }
    pub fn set_port_text(&mut self, value: String) {
        if self.port_text != value {
            self.port_text = value;
            self.result.take();
        }
    }
    pub fn result(&self) -> &PortParserResult {
        self.result.get_or_init(|| {
            if self.port_text.is_empty() {
                PortParserResult::EmptyInput(EmptyInput { expected: "a port number".into() })
            } else {
                match self.port_text.parse::<i64>() {
                    Ok(number) => match u16::try_from(number) {
                        Ok(port) => PortParserResult::UInt16(port),
                        Err(_) => PortParserResult::OutOfRange(OutOfRange { number }),
                    },
                    Err(_) => PortParserResult::NotInteger(NotInteger { text: self.port_text.clone() }),
                }
            }
        })
    }
}

#[test]
fn scalar_and_record_results_keep_their_payloads() {
    let mut parser = PortParser::new("8080".into());
    assert_eq!(parser.result(), &PortParserResult::UInt16(8080));
    parser.set_port_text("hello".into());
    assert_eq!(parser.result(), &PortParserResult::NotInteger(NotInteger { text: "hello".into() }));
    parser.set_port_text("70000".into());
    assert_eq!(parser.result(), &PortParserResult::OutOfRange(OutOfRange { number: 70000 }));
    parser.set_port_text(String::new());
    assert_eq!(parser.result(), &PortParserResult::EmptyInput(EmptyInput { expected: "a port number".into() }));
}
