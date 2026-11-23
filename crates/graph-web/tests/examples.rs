//! The Examples menu types an example into cells with its explanations: its comments stay in
//! the cells, and the answers a tour lists become question cells, each answering as listed.

use graph_web::examples::{example_cells, EXAMPLES};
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
fn examples_keep_their_comments_and_ask_their_questions() {
    let app = App::with_worker(Limits::default(), env!("CARGO_BIN_EXE_graph-web"));
    let mut questions = 0;
    for ex in EXAMPLES {
        let cells = example_cells(ex.id).expect("its cells");
        // every comment line of the source is in a cell (the answers' lines as questions)
        for line in ex.source.lines().map(str::trim) {
            if line.starts_with("//") && !line.contains(" => ") {
                assert!(
                    cells.iter().any(|c| c.lines().any(|l| l.trim() == line)),
                    "{}: `{line}` is kept",
                    ex.id
                );
            }
        }
        let body = json!(cells
            .iter()
            .enumerate()
            .map(|(k, c)| json!({ "id": format!("c{k}"), "code": c }))
            .collect::<Vec<_>>())
        .to_string();
        let r = app.handle(&Request {
            method: "POST".into(),
            path: "/api/notebook".into(),
            query: String::new(),
            body: format!("cells={}", enc(&body)),
            session: None,
            client: None,
        });
        let r: Value = serde_json::from_str(&r.body).unwrap();
        for (k, c) in cells.iter().enumerate() {
            let Some((_, answer)) = c.rsplit_once("// the answer: ") else {
                continue;
            };
            questions += 1;
            let got = r["results"]
                .as_array()
                .unwrap()
                .iter()
                .find(|x| x["id"] == format!("c{k}"))
                .unwrap_or_else(|| panic!("{}: no result for {c}", ex.id));
            assert_eq!(got["output"], answer.trim(), "{}: {c}", ex.id);
        }
    }
    assert!(questions > 100, "the tour's questions: {questions}");
}
