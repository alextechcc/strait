//! The Examples menu types an example into a literate notebook: its `//!` prose becomes
//! Markdown cells and its other blocks code cells, every comment kept; each code cell builds
//! and shows what its last line says it shows (`name: …   // => answer`), and each question
//! the prose's examples ask (`question // => answer`) is answered so in the notebook.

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

/// The examples of a Markdown text (its code blocks): each one's statements, and its
/// questions, each line `question // => answer`.
fn examples(md: &str) -> Vec<(String, Vec<(String, String)>)> {
    let mut out: Vec<(String, Vec<(String, String)>)> = Vec::new();
    let mut fenced = false;
    for l in md.lines() {
        if l.trim_start().starts_with("```") || l.trim_start().starts_with("~~~") {
            fenced = !fenced;
            if fenced {
                out.push((String::new(), Vec::new()));
            }
            continue;
        }
        let Some((statements, questions)) = out.last_mut().filter(|_| fenced) else {
            continue;
        };
        match l.split_once("// =>") {
            Some((q, a)) if !q.trim().is_empty() => {
                questions.push((q.trim().to_string(), a.trim().to_string()))
            }
            _ => {
                statements.push_str(l);
                statements.push('\n');
            }
        }
    }
    out
}

#[test]
fn examples_are_literate_notebooks_whose_questions_answer_as_written() {
    let app = App::with_worker(Limits::default(), env!("CARGO_BIN_EXE_graph-web"));
    let mut asked = 0;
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
        // the code cells, then one cell for each question of the prose
        let mut sent: Vec<Value> = Vec::new();
        let mut want: Vec<(String, String, String)> = Vec::new();
        for (k, c) in cells.iter().enumerate() {
            if c.markdown {
                sent.push(json!({ "id": format!("c{k}"), "code": c.code, "type": "markdown" }));
                for (e, (statements, questions)) in examples(&c.code).into_iter().enumerate() {
                    // what an example states is a cell of its own, before its questions
                    if !statements.trim().is_empty() {
                        sent.push(json!({ "id": format!("c{k}_{e}"), "code": statements }));
                    }
                    for (n, (q, a)) in questions.into_iter().enumerate() {
                        let id = format!("q{k}_{e}_{n}");
                        sent.push(json!({ "id": id, "code": q }));
                        want.push((id, q, a));
                    }
                }
            } else {
                sent.push(json!({ "id": format!("c{k}"), "code": c.code }));
                // a cell whose last line says what it shows: `name: …   // => answer`
                if let Some((_, a)) = c.code.lines().last().and_then(|l| l.split_once("// =>")) {
                    want.push((format!("c{k}"), c.code.clone(), a.trim().to_string()));
                }
            }
        }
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
        for x in results {
            let id = x["id"].as_str().unwrap();
            if id.starts_with('c') {
                assert_eq!(x["error"], false, "{}: cell {id}: {x}", ex.id);
            }
        }
        for (id, q, a) in want {
            asked += 1;
            let got = results
                .iter()
                .find(|x| x["id"] == id)
                .unwrap_or_else(|| panic!("{}: no result for `{q}`", ex.id));
            let out = got["output"].as_str().unwrap().trim();
            if a.starts_with("error") {
                assert!(
                    out.starts_with(&a),
                    "{}: `{q}` is `{out}`, not `{a}`",
                    ex.id
                );
            } else {
                assert_eq!(out, a, "{}: `{q}`", ex.id);
            }
        }
    }
    assert!(asked > 100, "the examples' questions: {asked}");
}
