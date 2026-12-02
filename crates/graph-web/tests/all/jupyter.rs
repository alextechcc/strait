//! Jupyter's ways in the notebook: Markdown cells (kept with the session, empty to the
//! program), and each answer's MIME bundle.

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

fn req(app: &App, sid: &mut Option<String>, method: &str, path: &str, body: &str) -> Value {
    let r = app.handle(&Request {
        method: method.into(),
        path: path.into(),
        query: String::new(),
        body: body.into(),
        session: sid.clone(),
        client: None,
    });
    if let Some(s) = &r.set_session {
        *sid = Some(s.clone());
    }
    serde_json::from_str(&r.body).expect("json")
}

#[test]
fn markdown_cells_are_kept_and_answers_carry_a_bundle() {
    let app = App::with_worker(Limits::default(), env!("CARGO_BIN_EXE_graph-web"));
    let mut sid = None;
    let cells = json!([
        { "id": "m", "code": "# Prices\nnot: a statement;", "type": "markdown" },
        { "id": "a", "code": "qty: 3;\nqty * 2" },
        { "id": "h", "code": "(Html: f\"<b>{qty}</b>\")" },
    ]);
    let r = req(&app, &mut sid, "POST", "/api/notebook", &format!("cells={}", enc(&cells.to_string())));
    let res = |id: &str| r["results"].as_array().unwrap().iter().find(|x| x["id"] == id).unwrap().clone();
    // a Markdown cell is nothing to the program: its text is not read as statements
    assert_eq!(res("m")["error"], false, "{r}");
    assert_eq!(res("m")["output"], "");
    assert_eq!(r["cells"][0]["type"], "markdown");
    assert_eq!(r["cells"][0]["code"], "# Prices\nnot: a statement;");
    // the answer's MIME bundle: the text always, the page as HTML
    assert_eq!(res("a")["bundle"]["text/plain"], "6");
    assert!(res("h")["bundle"]["text/html"].as_str().unwrap().contains("<b>3</b>"), "{r}");
    // kept with the session
    let n = req(&app, &mut sid, "GET", "/api/notebook", "");
    assert_eq!(n["cells"][0]["type"], "markdown");
    assert_eq!(n["cells"][0]["code"], "# Prices\nnot: a statement;");
    assert!(n["cells"][1].get("type").is_none());
}
