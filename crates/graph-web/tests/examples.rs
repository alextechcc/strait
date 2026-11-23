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

#[test]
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
