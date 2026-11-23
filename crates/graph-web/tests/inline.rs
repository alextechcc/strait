//! The values shown inline (`GET /api/tree`): each name with the cell and the line its
//! statement ends on (`lines`), so the page writes the value at the end of that line; and,
//! with values given, the same names narrowed, each with what it was before them (`base`): the
//! runtime state the page shows inline is what differs from its `base`.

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

#[test]
fn each_name_has_its_line_and_narrows_with_the_values_given() {
    let app = App::with_worker(Limits::default(), env!("CARGO_BIN_EXE_graph-web"));
    let mut sid = None;
    let cells = json!([
        { "id": "a", "code": "// the inputs\nprice: Int32 & >= 0 & <= 100;\nqty: in 1..=9" },
        { "id": "b", "code": "total: price * qty;\nOrder: {\n  n: Int32,\n  twice: n * 2,\n};\nbig: Order & { n: total };\nknown: 3 * 2;" },
    ]);
    call(&app, &mut sid, "POST", "/api/notebook", "", format!("cells={}", enc(&cells.to_string())));
    let v = call(&app, &mut sid, "GET", "/api/tree", "given=%5B%5D", String::new());
    let at = |n: &str| (v["lines"][n]["cell"].clone(), v["lines"][n]["line"].clone());
    assert_eq!(at("price"), (json!("a"), json!(1)));
    // a statement written last without its `;` is one all the same
    assert_eq!(at("qty"), (json!("a"), json!(2)));
    assert_eq!(at("total"), (json!("b"), json!(0)));
    // a struct written on several lines: its value goes after the line it ends on
    assert_eq!(at("Order"), (json!("b"), json!(4)));
    assert_eq!(v["lines"]["Order"]["first"], 1);
    assert_eq!(at("big"), (json!("b"), json!(5)));
    let text = |v: &Value, n: &str| {
        v["names"].as_array().unwrap().iter().find(|x| x["label"] == n).map(|x| x["text"].clone()).unwrap_or_default()
    };
    assert_eq!(text(&v, "total"), "Int & >= 0 & <= 900");
    assert!(v["inputs"]["price"].is_object() && v["inputs"]["qty"].is_object(), "{v:#}");
    // given values: every name narrows
    let given = json!([["price", "5", "value"], ["qty", "3", "value"]]).to_string();
    let v = call(&app, &mut sid, "GET", "/api/tree", &format!("given={}", enc(&given)), String::new());
    assert_eq!(text(&v, "total"), "15");
    // runtime state: what was narrowed by the values given says what it was before them
    let node = |v: &Value, n: &str| v["names"].as_array().unwrap().iter().find(|x| x["label"] == n).cloned().unwrap();
    assert_eq!(node(&v, "total")["base"], "Int & >= 0 & <= 900");
    // what the program decides alone is the same either way: no runtime state, no hint
    assert_eq!(node(&v, "known")["base"], node(&v, "known")["text"]);
    // a struct's fields are its children
    let big = v["names"].as_array().unwrap().iter().find(|x| x["label"] == "big").unwrap();
    let twice = big["children"].as_array().unwrap().iter().find(|c| c["label"] == "twice").unwrap();
    assert_eq!(twice["text"], "30");
}
