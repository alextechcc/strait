//! A numeric success and structured failures cross the Rust boundary as one enum.
graph::graph! {
    Error: { kind: Str };
    EmptyInput: Error: { kind: "empty", expected: Str };
    NotInteger: Error: { kind: "not_integer", text: Str };
    OutOfRange: Error: { kind: "out_of_range", number: Int64, minimum: 0, maximum: 65535 };
    Timeout: Error: { kind: "timeout", service: Str };
    AccessDenied: Error: { kind: "denied", resource: Str };
    ErrorSet: EmptyInput | NotInteger | OutOfRange | Timeout | AccessDenied;
    parse_port: { text: Str,
        value: match text {
            "" => EmptyInput: { expected: "a port number" },
            input_ => match input_.int {
                port_: UInt16 => port_,
                NotANumber => NotInteger: { text: input_ },
                outside_ => OutOfRange: { number: outside_ },
            },
        },
    };
    port_text: Str;
    PortParser: { port_text, result: (parse_port: { text: port_text }).value };
    PortParser.build.visible: true;
}

#[test]
fn scalar_success_and_error_records_are_exported_with_payloads() {
    let mut parser = PortParser::new(PortParserInputs { port_text: "8080".into() });
    assert_eq!(format!("{:?}", parser.result()), "UInt16(8080)");
    parser.set_port_text("hello");
    assert!(format!("{:?}", parser.result()).contains("NotInteger(NotInteger { text: \"hello\" }"));
    parser.set_port_text("70000");
    assert!(format!("{:?}", parser.result()).contains("number: 70000"));
    parser.set_port_text("-1");
    assert!(format!("{:?}", parser.result()).contains("number: -1"));
    parser.set_port_text(String::new());
    assert!(format!("{:?}", parser.result()).contains("a port number"));
    parser.set_port_text("443");
    assert_eq!(format!("{:?}", parser.result()), "UInt16(443)");
}
