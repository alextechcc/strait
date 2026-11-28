//! The Library pane: every example runs in a cell of its own and answers without an error,
//! and the pane's list is served without a session.

use graph_web::library::{ENTRIES, GROUPS};
use graph_web::notebook::{run, Cell};
use graph_web::{App, Limits, Request};
use serde_json::Value;

#[test]
fn every_library_example_answers() {
    let mut bad = Vec::new();
    for e in ENTRIES {
        assert!(
            GROUPS.iter().any(|(g, _)| *g == e.group),
            "{}: no group {}",
            e.name,
            e.group
        );
        if e.example.is_empty() {
            continue;
        }
        let r = run(
            "",
            vec![Cell {
                id: "a".into(),
                code: e.example.into(),
            }],
        );
        let out = &r.results[0];
        if out.error
            || out.output.trim().is_empty()
            || out.output.contains("waiting")
            || out.output.trim() == "never"
        {
            bad.push(format!("{}: {} => {}", e.name, e.example, out.output));
        }
        // a question defines nothing: putting it in a cell cannot clash with a name
        assert!(r.typed.is_empty(), "{} defines a name", e.name);
    }
    assert!(
        bad.is_empty(),
        "examples that do not answer:\n{}",
        bad.join("\n")
    );
}

#[test]
fn the_library_is_served_without_a_session() {
    let app = App::with_worker(Limits::default(), env!("CARGO_BIN_EXE_graph-web"));
    let r = app.handle(&Request {
        method: "GET".into(),
        path: "/api/library".into(),
        ..Default::default()
    });
    assert!(r.set_session.is_none());
    let v: Value = serde_json::from_str(&r.body).unwrap();
    assert_eq!(v["groups"].as_array().unwrap().len(), GROUPS.len());
    assert_eq!(v["entries"].as_array().unwrap().len(), ENTRIES.len());
    let split = v["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == "split")
        .unwrap();
    assert_eq!(split["give"], "text, by");
    assert_eq!(split["read"], "parts");
}
