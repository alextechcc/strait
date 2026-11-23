//! "View Rust implementation" (`GET /api/rust_for?name=…`): the Rust `graph!` writes for one
//! name, as if the program exported it, made by the same code generator; the items about
//! the name and those they use, and the whole expansion; or the compiler's reason.

use graph_web::{App, Limits, Request};
use serde_json::{json, Value};

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

fn call(app: &App, sid: &mut Option<String>, method: &str, path: &str, query: &str, body: String) -> Value {
    let r = app.handle(&Request { method: method.into(), path: path.into(), query: query.into(), body, session: sid.clone(), client: None });
    if let Some(s) = &r.set_session {
        *sid = Some(s.clone());
    }
    serde_json::from_str(&r.body).unwrap()
}

fn with_cells(cells: &[&str]) -> (App, Option<String>) {
    let app = App::with_worker(Limits::default(), env!("CARGO_BIN_EXE_graph-web"));
    let mut sid = None;
    let cs: Vec<Value> = cells.iter().enumerate().map(|(i, c)| json!({ "id": format!("c{i}"), "code": c })).collect();
    call(&app, &mut sid, "POST", "/api/notebook", "", format!("cells={}", enc(&Value::Array(cs).to_string())));
    (app, sid)
}

#[test]
fn a_struct_not_exported_gets_its_rust() {
    let (app, mut sid) = with_cells(&["Room: { w: Int32, h: Int32, area: w * h };", "other: { n: Int32, twice: n * 2 };"]);
    let v = call(&app, &mut sid, "GET", "/api/rust_for", "name=Room", String::new());
    let focused = v["focused"].as_str().unwrap_or_else(|| panic!("{v:#}"));
    assert!(focused.contains("pub struct Room"), "{focused}");
    // the field worked out has its getter
    assert!(focused.contains("fn area("), "{focused}");
    // and nothing about another name
    assert!(!focused.contains("Other"), "{focused}");
    assert!(v["whole"].as_str().unwrap().contains("pub struct Room"));
    assert_eq!(v["items"], json!(["Room"]));
    // asked again for the same program: the same answer
    assert_eq!(call(&app, &mut sid, "GET", "/api/rust_for", "name=Room", String::new()), v);
}

#[test]
fn a_name_with_no_rust_form_says_why() {
    let (app, mut sid) = with_cells(&["n: Int;"]);
    let v = call(&app, &mut sid, "GET", "/api/rust_for", "name=n", String::new());
    assert!(v["error"].as_str().is_some_and(|e| e.contains("E-")), "{v:#}");
    let v = call(&app, &mut sid, "GET", "/api/rust_for", "name=a%20b", String::new());
    assert!(v["error"].is_string());
}
