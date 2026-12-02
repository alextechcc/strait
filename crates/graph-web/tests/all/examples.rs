//! The Examples menu types an example into a literate notebook: its `//!` prose becomes
//! Markdown cells and its other blocks code cells, every comment kept, and every cell
//! builds. A result an example pins is pinned by the language itself, with a second
//! statement about the same name (`whole: 1;`): a wrong one does not build.

use graph_web::examples::{example_notebook, EXAMPLES};
use graph_web::{App, Limits, Request};
use serde_json::{json, Value};

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    use super::*;

    #[test]
    #[ignore = "slow: the full tier"]
    fn examples_are_literate_notebooks_whose_cells_build() {
        let app = App::with_worker(Limits::default(), env!("CARGO_BIN_EXE_graph-web"));
        for ex in EXAMPLES {
            let cells = example_notebook(ex.id).expect("its cells");
            // a title and an introduction first, in Markdown
            assert!(
                cells[0].markdown && cells[0].code.starts_with("# "),
                "{}: {:?}",
                ex.id,
                cells[0]
            );
            assert!(cells.iter().any(|c| !c.markdown), "{}: code", ex.id);
            // every comment line of the source is in a cell: `//!` lines as Markdown, the others
            // in code
            for line in ex.source.lines().map(str::trim) {
                if let Some(md) = line.strip_prefix("//!") {
                    let md = md.strip_prefix(' ').unwrap_or(md);
                    assert!(
                        cells
                            .iter()
                            .any(|c| c.markdown && c.code.lines().any(|l| l == md)),
                        "{}: `{line}` is in a Markdown cell",
                        ex.id
                    );
                } else if line.starts_with("//") {
                    assert!(
                        cells
                            .iter()
                            .any(|c| !c.markdown && c.code.lines().any(|l| l.trim() == line)),
                        "{}: `{line}` is in a code cell",
                        ex.id
                    );
                }
            }
            // every cell, Markdown as Markdown (empty to the program)
            let sent: Vec<Value> = cells
                .iter()
                .enumerate()
                .map(|(k, c)| {
                    if c.markdown {
                        json!({ "id": format!("c{k}"), "code": c.code, "type": "markdown" })
                    } else {
                        json!({ "id": format!("c{k}"), "code": c.code })
                    }
                })
                .collect();
            let r = app.handle(&Request {
                method: "POST".into(),
                path: "/api/notebook".into(),
                query: String::new(),
                body: format!("cells={}", enc(&Value::Array(sent).to_string())),
                session: None,
                client: None,
            });
            let r: Value = serde_json::from_str(&r.body).unwrap();
            let results = r["results"]
                .as_array()
                .unwrap_or_else(|| panic!("{}: {r}", ex.id));
            assert!(!results.is_empty(), "{}: {r}", ex.id);
            for x in results {
                assert_eq!(x["error"], false, "{}: {x}", ex.id);
            }
        }
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn parser_type_assertions_detect_missing_and_additional_errors() {
        let app = App::with_worker(Limits::default(), env!("CARGO_BIN_EXE_graph-web"));
        // the notebook as one cell: its program, the REPL's commands kept
        let notebook = EXAMPLES.iter().find(|ex| ex.id == "error-sets").unwrap().source;
        let source = graph_syntax::notebook::program(notebook).replace("\n// :", "\n:");
        let source = source.as_str();
        let check = |source: &str| -> Value {
            let r = app.handle(&Request {
                method: "POST".into(),
                path: "/api/notebook".into(),
                query: String::new(),
                body: format!("cells={}", enc(&json!([{ "id": "errors", "code": source }]).to_string())),
                session: None,
                client: None,
            });
            assert_eq!(r.status, 200, "{}", r.body);
            serde_json::from_str(&r.body).unwrap()
        };

        let original = check(source);
        assert_eq!(original["results"][0]["error"], false, "{original}");
        let output = original["results"][0]["output"].as_str().unwrap();
        assert_eq!(output.matches("ok: inferred type is").count(), 3, "{output}");

        // Extending the shared vocabulary alone does not widen the inferred result.
        let catalog = source.replacen(
            "ErrorSet: EmptyInput | NotInteger | OutOfRange | Timeout | AccessDenied;",
            "ErrorSet: EmptyInput | NotInteger | OutOfRange | Timeout | AccessDenied | { kind: \"disk_full\" };",
            1,
        );
        assert_ne!(catalog, source);
        let r = check(&catalog);
        assert_eq!(r["results"][0]["error"], false, "{r}");

        // A new parser failure is reported by the assertions, including after forwarding.
        let widened = source.replacen(
            "written => match written.int {",
            "\"timeout\" => Timeout: { service: \"settings\" },\n        written => match written.int {",
            1,
        );
        assert_ne!(widened, source);
        let r = check(&widened);
        assert_eq!(r["results"][0]["error"], true, "{r}");
        let diagnostic = r["results"][0]["output"].as_str().unwrap();
        assert_eq!(diagnostic.matches("E-TYPE-ASSERT").count(), 3, "{diagnostic}");
        assert!(diagnostic.contains("timeout"), "{diagnostic}");

        // Updating the expected sets restores all checks, without changing the parser's type.
        let expect_timeout = |source: &str| source.replacen(
            "| NotInteger | OutOfRange;",
            "| NotInteger | OutOfRange | (Timeout: { service: \"settings\" });",
            1,
        ).replace(
            "ExpectedRemainingErrors: NotInteger | OutOfRange;",
            "ExpectedRemainingErrors: NotInteger | OutOfRange | (Timeout: { service: \"settings\" });",
        );
        let updated = expect_timeout(&widened);
        assert_ne!(updated, widened);
        let r = check(&updated);
        assert_eq!(r["results"][0]["error"], false, "{r}");

        // An expected set that includes an error the parser cannot produce also fails.
        let r = check(&expect_timeout(source));
        assert_eq!(r["results"][0]["error"], true, "{r}");

        // Matching discriminators alone is insufficient: a wrong payload type is rejected.
        let wrong_payload = source.replacen("| NotInteger | OutOfRange;", "| NotInteger | { ..OutOfRange, number: Str };", 1);
        assert_ne!(wrong_payload, source);
        let r = check(&wrong_payload);
        assert_eq!(r["results"][0]["error"], true, "{r}");
    }
}
