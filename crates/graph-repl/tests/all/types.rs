//! Inferred result sets can be inspected and checked without constraining the computation.
use graph_repl::repl::Repl;

fn parser() -> Repl {
    let source = include_str!("../../../graph-web/examples/error_sets.graph");
    let source = source.lines()
        .filter(|line| !line.trim_start().starts_with(':'))
        .collect::<Vec<_>>().join("\n");
    Repl::with_source(&source).expect("parser builds")
}

#[test]
fn type_inspection_shows_inferred_alternatives_without_inputs() {
    let mut r = parser();
    let result = r.line(":type parse_port.value");
    for expected in ["empty", "not_integer", "out_of_range", "UInt16"] {
        assert!(result.contains(expected), "{result}");
    }
    assert!(!result.contains("timeout") && !result.contains("denied"), "{result}");
    let errors = r.line(":type (parse_port.value: Error)");
    assert!(!errors.contains("UInt16"), "{errors}");
    assert!(errors.contains("out_of_range"), "{errors}");
    for payload in ["expected:", "text: Str", "number: Int64", "minimum: 0", "maximum: 65535"] {
        assert!(errors.contains(payload), "{errors}");
    }
    assert_eq!(r.line(":type (parse_port: { text: \"8080\" }).value"), "8080");
}

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    use super::*;

    #[test]
    #[ignore = "slow: the full tier"]
    fn type_assertions_check_both_directions_and_do_not_narrow() {
        let mut r = parser();
        let before = r.line(":type parse_port.value");
        let typed = r.typed().to_vec();
        // Alternative order and named numeric sets do not change the inferred set.
        let exact = r.line(":assert-type parse_port.value = ExpectedErrors | UInt16");
        assert!(exact.starts_with("ok:"), "{exact}");
        for expected in [
            "UInt16 | (Error: { kind: \"empty\" | \"not_integer\" })",
            "UInt16 | Error",
            "UInt16 | { kind: \"different\" }",
            "UInt16 | { kind: Str }",
        ] {
            let answer = r.line(&format!(":assert-type parse_port.value = {expected}"));
            assert!(answer.starts_with("error E-TYPE-ASSERT:"), "{answer}");
        }
        assert_eq!(r.line(":type parse_port.value"), before);
        assert_eq!(r.typed(), typed);
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn type_assertions_check_payload_fields_and_bounds() {
        let mut r = parser();
        let exact = r.line(":assert-type (parse_port.value: Error) = ExpectedErrors");
        assert!(exact.starts_with("ok:"), "{exact}");
        let others = "ExpectedErrors: { kind: \"empty\" | \"not_integer\" }";
        for wrong in [
            "{ kind: \"out_of_range\", number: Str, minimum: 0, maximum: 65535 }",
            "{ kind: \"out_of_range\", number: Int64, minimum: 0, maximum: 65534 }",
            "{ kind: \"out_of_range\", number: Int64, maximum: 65535 }",
        ] {
            let answer = r.line(&format!(":assert-type (parse_port.value: Error) = ({others}) | ({wrong})"));
            assert!(answer.starts_with("error E-TYPE-ASSERT:"), "{answer}");
        }
    }
}

#[test]
fn type_commands_report_bad_requests() {
    let mut r = parser();
    assert!(r.line(":type unknown.value").starts_with("error E-NAME"));
    assert!(r.line(":assert-type parse_port.value").starts_with("error E-TYPE-ASSERT"));
    assert!(r.line(":type").contains(":type expression"));
}

#[test]
fn payload_inspection_does_not_erase_relations_between_fields() {
    let mut r = Repl::with_source("Dependent: { a: Int32, b: a + 1 };").unwrap();
    let answer = r.line(":assert-type Dependent = { a: Int32, b: Int }");
    assert!(answer.starts_with("error E-TYPE-ASSERT:"), "{answer}");
}
