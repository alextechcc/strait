//! The notebook page: cells run together, the examples loaded into cells, the Runtime tree
//! with its inputs, and the Visualizer's steps carrying the path of what they compute.

use graph_web::{App, Limits, Request};
use serde_json::{json, Value};

fn app() -> App {
    App::with_worker(Limits::default(), env!("CARGO_BIN_EXE_graph-web"))
}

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

fn call(
    app: &App,
    sid: &mut Option<String>,
    method: &str,
    path: &str,
    body: &[(&str, &str)],
) -> graph_web::Response {
    let (path, query) = match path.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (path.to_string(), String::new()),
    };
    let body = body
        .iter()
        .map(|(k, v)| format!("{}={}", enc(k), enc(v)))
        .collect::<Vec<_>>()
        .join("&");
    let r = app.handle(&Request {
        method: method.into(),
        path,
        query,
        body,
        session: sid.clone(),
        client: None,
    });
    if let Some(s) = &r.set_session {
        *sid = Some(s.clone());
    }
    r
}

fn req(
    app: &App,
    sid: &mut Option<String>,
    method: &str,
    path: &str,
    body: &[(&str, &str)],
) -> Value {
    let r = call(app, sid, method, path, body);
    assert_eq!(r.status, 200, "{}", r.body);
    serde_json::from_str(&r.body).expect("json")
}

fn run(app: &App, sid: &mut Option<String>, cells: &[(&str, &str)]) -> Value {
    let cells: Vec<Value> = cells
        .iter()
        .map(|(id, code)| json!({ "id": id, "code": code }))
        .collect();
    req(
        app,
        sid,
        "POST",
        "/api/notebook",
        &[("cells", &Value::Array(cells).to_string())],
    )
}

fn out(r: &Value, id: &str) -> String {
    r["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == id)
        .map(|x| x["output"].as_str().unwrap().to_string())
        .unwrap_or_default()
}

#[test]
fn cells_run_together_and_only_expressions_answer() {
    let app = app();
    let mut sid = None;
    // order does not matter: `b` reads `a`, defined in a later cell
    let r = run(
        &app,
        &mut sid,
        &[
            ("1", "b: a + 1;\nb * 2"),
            ("2", "a: 20;"),
            ("3", "p: { x: a, y: b };\np"),
        ],
    );
    assert_eq!(out(&r, "1"), "42");
    assert_eq!(
        out(&r, "2"),
        "",
        "a statement that binds a name shows nothing"
    );
    assert_eq!(out(&r, "3"), "{ x: 20, y: 21 }");
    // editing a cell runs everything again, and says which results changed
    let r = run(
        &app,
        &mut sid,
        &[
            ("1", "b: a + 1;\nb * 2"),
            ("2", "a: 1;"),
            ("3", "p: { x: a, y: b };\np"),
        ],
    );
    assert_eq!(out(&r, "1"), "4");
    let changed: Vec<&Value> = r["results"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x["changed"] == true)
        .collect();
    assert_eq!(changed.len(), 2);
    // the session is the statements of all cells
    let s = req(&app, &mut sid, "GET", "/api/session", &[]);
    assert_eq!(s["typed"].as_array().unwrap().len(), 3);
    // an error shows under its cell; the other cells still run
    let r = run(
        &app,
        &mut sid,
        &[("1", "a: 1;"), ("2", "z: nothing_here;"), ("3", "a + 1")],
    );
    let bad = &r["results"][1];
    assert_eq!(bad["error"], true, "{r}");
    assert_eq!(out(&r, "3"), "2");
    // commands work in a cell
    let r = run(
        &app,
        &mut sid,
        &[("1", "q: { n: Int32, d: n * 2 };"), ("2", ":left q")],
    );
    assert!(out(&r, "2").contains("q:"), "{r}");
    // `:undo` takes back the cell above; `:drop name` every statement about it
    let r = run(
        &app,
        &mut sid,
        &[("1", "a: 1;"), ("2", "b: 2;"), ("3", ":undo"), ("4", "a")],
    );
    assert_eq!(r["cells"].as_array().unwrap().len(), 2);
    let r = run(
        &app,
        &mut sid,
        &[
            ("1", "a: 1;\nc: 3;"),
            ("2", "a: 1;"),
            ("3", ":drop a"),
            ("4", "c"),
        ],
    );
    assert_eq!(r["cells"].as_array().unwrap().len(), 2, "{r}");
    assert_eq!(r["cells"][0]["code"], "c: 3;");
    // the notebook is kept with the session
    let s = req(&app, &mut sid, "GET", "/api/notebook", &[]);
    assert_eq!(s["cells"].as_array().unwrap().len(), 2);
    // and its program is saved as one file (`/api/export`)
    let e = call(&app, &mut sid, "GET", "/api/export", &[]);
    assert_eq!(e.body.trim(), "c: 3;");
    assert!(String::from_utf8_lossy(&e.to_bytes())
        .contains("Content-Disposition: attachment; filename=\"session.graph\""));
}

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    use super::*;

    #[test]
    #[ignore = "slow: the full tier"]
    fn every_example_types_into_cells_that_build() {
        let app = app();
        let ex = req(&app, &mut None, "GET", "/api/examples", &[]);
        for e in ex["examples"].as_array().unwrap() {
            let id = e["id"].as_str().unwrap();
            let mut sid = None;
            let r = req(&app, &mut sid, "GET", &format!("/api/example?id={id}"), &[]);
            let cells: Vec<String> = r["cells"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| c.as_str().unwrap().to_string())
                .collect();
            assert!(!cells.is_empty(), "{id}");
            let ids: Vec<String> = (0..cells.len()).map(|k| format!("c{k}")).collect();
            let pairs: Vec<(&str, &str)> = ids
                .iter()
                .map(String::as_str)
                .zip(cells.iter().map(String::as_str))
                .collect();
            let r = run(&app, &mut sid, &pairs);
            for x in r["results"].as_array().unwrap() {
                assert_eq!(x["error"], false, "example {id}: {x}");
            }
            // the same session as typing its statements a line at a time
            let typed = req(&app, &mut sid, "GET", "/api/session", &[])["typed"].clone();
            let mut other = None;
            for c in &cells {
                // a cell's last statement is written without its `;`, to be shown: typed, it
                // takes its `;` again
                for (_, st) in graph_web::examples::statements(c) {
                    // a REPL command (`:type …`, `:assert-type …` in a `.repl` example) answers
                    // when typed: its answer is not an error, and it is not a statement kept
                    if st.trim_start().starts_with(':') {
                        let o = req(&app, &mut other, "POST", "/api/line", &[("line", &st)]);
                        let out = o["output"].as_str().unwrap_or("");
                        assert!(!out.is_empty() && !out.starts_with("error"), "example {id}: typing `{st}`: {out}");
                        continue;
                    }
                    let st = if st.trim_end().ends_with(';') { st } else { format!("{st};") };
                    let o = req(&app, &mut other, "POST", "/api/line", &[("line", &st)]);
                    // a statement that builds answers nothing, or the warnings of its line
                    let out = o["output"].as_str().unwrap_or("error");
                    assert!(out.is_empty() || out.starts_with("warning "), "example {id}: typing `{st}`: {out}");
                }
            }
            let typed2 = req(&app, &mut other, "GET", "/api/session", &[])["typed"].clone();
            assert_eq!(typed, typed2, "example {id}");
        }
    }
}

fn find<'a>(t: &'a Value, path: &str) -> Option<&'a Value> {
    if t["path"] == path {
        return Some(t);
    }
    t["children"].as_array()?.iter().find_map(|c| find(c, path))
}

fn tree(app: &App, sid: &mut Option<String>, given: Value) -> Value {
    req(
        app,
        sid,
        "GET",
        &format!("/api/tree?given={}", enc(&given.to_string())),
        &[],
    )
}

fn root<'a>(t: &'a Value, name: &str) -> &'a Value {
    t["names"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["label"] == name)
        .unwrap_or_else(|| panic!("no {name} in {t}"))
}

#[test]
fn the_runtime_tree_gives_inputs_and_recomputes() {
    let app = app();
    let mut sid = None;
    run(&app, &mut sid, &[
        ("1", "a: F64;\nn: Int32: > 2;\non: Bool;\nlabel: Str;"),
        ("2", "scale: { a, n, on, label, double: a * 2.0, more: n + 1 };\nk: 5;"),
    ]);
    let t = tree(&app, &mut sid, json!([]));
    let s = root(&t, "scale");
    // every value written as the language writes it, with its path
    assert_eq!(find(root(&t, "k"), "k").unwrap()["text"], "5");
    // the inputs are the names that are sets and that `scale` takes; each says where it
    // could start (Rust's Default when it is in the set, else the least member), but none
    // is started: what follows from them is a set too
    let input = |t: &Value, p: &str| root(t, p)["input"].clone();
    assert_eq!(input(&t, "a")["start"], "0f64");
    assert_eq!(input(&t, "a")["rust_default"], true);
    assert_eq!(input(&t, "n")["start"], "3");
    assert_eq!(input(&t, "n")["rust_default"], false);
    assert_eq!(input(&t, "on")["start"], "false");
    assert_eq!(input(&t, "label")["start"], "\"\"");
    assert_eq!(input(&t, "n")["given"], Value::Null);
    assert!(t["inputs"].get("scale.n").is_none(), "a field is not an input: {t}");
    let more = find(s, "scale.more").unwrap()["text"].as_str().unwrap().to_string();
    assert!(more.starts_with("Int"), "a set: {more}");
    // a value given narrows what follows from it, down to one value
    let t = tree(
        &app,
        &mut sid,
        json!([["a", "2.5", "F64"], ["n", "10", "Int32"]]),
    );
    let s = root(&t, "scale");
    assert_eq!(find(s, "scale.double").unwrap()["text"], "5f64");
    assert_eq!(find(s, "scale.more").unwrap()["text"], "11");
    assert_eq!(input(&t, "n")["given"], "10");
    // a value outside the set is not taken
    let t = tree(&app, &mut sid, json!([["n", "1", "Int32"]]));
    assert!(t["refused"].is_string(), "{t}");
    assert_eq!(find(root(&t, "scale"), "scale.more").unwrap()["text"], more);
}

fn example(app: &App, sid: &mut Option<String>, id: &str) {
    let r = req(app, sid, "GET", &format!("/api/example?id={id}"), &[]);
    let cells: Vec<String> = r["cells"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap().to_string())
        .collect();
    let ids: Vec<String> = (0..cells.len()).map(|k| format!("c{k}")).collect();
    let pairs: Vec<(&str, &str)> = ids
        .iter()
        .map(String::as_str)
        .zip(cells.iter().map(String::as_str))
        .collect();
    run(app, sid, &pairs);
}

#[test]
fn the_inputs_example_takes_values_of_every_shape() {
    let app = app();
    let mut sid = None;
    example(&app, &mut sid, "inputs");
    let t = tree(&app, &mut sid, json!([]));
    let input = |p: &str| t["inputs"][p].clone();
    assert_eq!(input("number")["start"], "1");
    assert_eq!(input("note")["start"], "None");
    assert_eq!(input("rush")["start"], "false");
    assert_eq!(input("items")["start"], "[]");
    assert_eq!(input("size")["start"], "Small");
    assert_eq!(input("code")["start"], Value::Null, "a regex text: pick a value");
    // edits of each shape, written as the language writes values
    let t = tree(
        &app,
        &mut sid,
        json!([
            ["code", "\"ABC\"", "value"],
            ["note", "\"fragile\"", "value"],
            ["size", "Large", "value"],
            ["items", "[{ name: \"tea\", qty: 2 }, { name: \"jam\", qty: 1 }]", "value"],
        ]),
    );
    assert!(t["refused"].is_null(), "{t}");
    let o = root(&t, "Order");
    assert_eq!(find(o, "Order.count").unwrap()["text"], "2");
    assert_eq!(find(o, "Order.label").unwrap()["text"], "\"ABC x2\"");
    assert_eq!(find(o, "Order.pieces").unwrap()["text"], "3");
    // refused: a text the regex does not match, a list member outside its set
    for bad in [
        json!([["code", "\"abc\"", "value"]]),
        json!([["items", "[{ name: \"tea\", qty: 0 }]", "value"]]),
    ] {
        let t = tree(&app, &mut sid, bad.clone());
        assert!(t["refused"].is_string(), "{bad}: {t}");
    }
}

#[test]
fn only_template_values_get_notebook_previews() {
    let app = app();
    let mut sid = None;
    let r = run(&app, &mut sid, &[
        ("1", "card: { who: Str, html: Html: { template: \"<p id=\\\"w\\\">{}</p>\", values: [who] } }; sam: card: { who: \"Sam\" };"),
        ("2", "sam"),
        ("3", "sam.html"),
        ("4", "plain: { html: \"<p>ordinary text</p>\" }; plain"),
        ("5", "plain.html"),
        ("6", "message: Template: { template: \"Hello, {}!\", values: [\"Sam\"] }; message"),
        ("7", "another_name: sam.html; another_name"),
        ("8", "sam.html is Template"),
    ]);
    assert!(r["error"].is_null(), "{r}");
    let res = &r["results"];
    assert!(res[1]["html"].is_null(), "a page container is a value: {r}");
    assert_eq!(res[2]["html"], "<p id=\"w\">Sam</p>", "{r}");
    assert!(res[3]["html"].is_null());
    assert!(res[4]["html"].is_null(), "a string is not Html");
    assert!(res[5]["html"].is_null());
    // a template is a text (OPEN_QUESTIONS 138): shown as the text it is, with no preview
    assert!(res[5]["template"].is_null(), "{r}");
    assert_eq!(res[5]["output"], "\"Hello, Sam!\"", "{r}");
    assert_eq!(
        res[6]["html"], res[2]["html"],
        "recognition follows the type, not the name"
    );
    assert_eq!(res[7]["output"], "false", "Html is not a Template: its text is `html`, not `value`");
    let t = tree(&app, &mut sid, json!([]));
    assert!(root(&t, "sam")["html"].is_null());
    let page = call(&app, &mut None, "GET", "/", &[]).body;
    // a page's frame runs its scripts (daisyUI, Tailwind) and stays reachable by the notebook
    assert!(page.contains("sandbox=\"allow-same-origin allow-scripts\""));
    assert!(
        !page.contains("function pageBox("),
        "Runtime renders values, not pages"
    );
}

#[test]
fn an_html_text_previews_as_html() {
    let app = app();
    let mut sid = None;
    let r = run(&app, &mut sid, &[
        ("1", "card: { who: Str, html: Html: f\"<p id=\\\"w\\\">{who}</p>\" }; sam: card: { who: \"S{a}m\" };"),
        ("2", "sam.html"),
        ("3", "f\"<b>{sam.who}</b>\""),
        ("4", "f\"Hello, {sam.who:>6}!\""),
    ]);
    assert!(r["error"].is_null(), "{r}");
    let res = &r["results"];
    // the values are kept apart from the text: a `{` in them is only a character
    assert_eq!(res[1]["html"], "<p id=\"w\">S{a}m</p>", "{r}");
    assert!(res[2]["html"].is_null(), "an f text is a text: {r}");
    assert_eq!(res[2]["output"], "\"<b>S{a}m</b>\"", "{r}");
    // a template is a `Str` (OPEN_QUESTIONS 138): shown as the text it is
    assert_eq!(res[3]["output"], "\"Hello,  S{a}m!\"", "{r}");
}

#[test]
fn steps_carry_the_path_of_what_they_compute() {
    let app = app();
    let mut sid = None;
    run(
        &app,
        &mut sid,
        &[(
            "1",
            "pace: { km: F64, minutes: F64, per_km: minutes / km };",
        )],
    );
    let r = req(&app, &mut sid, "GET", "/api/steps?name=pace", &[]);
    let paths: Vec<String> = r["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["path"].as_str().unwrap().to_string())
        .collect();
    assert!(paths.contains(&"pace.per_km".to_string()), "{r}");
    assert!(paths.contains(&"pace.km".to_string()), "{r}");
    // each path is a node of the Runtime tree
    run(&app, &mut sid, &[("1", "pace: { km: F64, minutes: F64, per_km: minutes / km, nested: { twice: per_km * 2.0 } };")]);
    let t = tree(&app, &mut sid, json!([]));
    // a field of a struct is not an input: one nothing decides is not known
    assert!(t["inputs"].as_object().unwrap().is_empty(), "{t}");
    for p in paths.iter().filter(|p| !p.is_empty()) {
        assert!(find(root(&t, "pace"), p).is_some(), "{p}");
    }
}

const FORM: &str = "Small: id;\nLarge: id;\nCircle: { r: F64 };\nSquare: { side: F64 };\nItem: { name: Str, qty: Int32: >= 1 };\nitems: [Item; <= 3];\nshape: Circle | Square;\nspot:  { x: Int32, y: Int32 };\nnote:  Str | None;\nform: {\n    items, shape, spot, note,\n    n:      items.len,\n};";

/// `FORM` with a map and a set held as data among its fields.
fn form_with_maps() -> String {
    let maps = "Prices[k for [k, v] in [[Str, Int32]; _]]: v;\n";
    maps.to_string()
        + &FORM.replace(
            "note:  Str | None;",
            "note:  Str | None;\nprices: Prices: {};",
        )
        .replace(
            "items, shape, spot, note,",
            "items, shape, spot, note, prices,",
        )
}

fn form(app: &App, sid: &mut Option<String>) {
    let r = run(app, sid, &[("1", FORM)]);
    assert_eq!(r["results"][0]["error"], false, "{r}");
}

fn shape(t: &Value, path: &str) -> Value {
    t["inputs"][path]["shape"].clone()
}

#[test]
fn a_list_input_has_rows_capped_by_its_bound() {
    let app = app();
    let mut sid = None;
    form(&app, &mut sid);
    let t = tree(&app, &mut sid, json!([]));
    let s = shape(&t, "items");
    assert_eq!(s["kind"], "list");
    assert_eq!(s["max"], 3, "`len: <= 3`");
    // each row is the member's editor: a struct of its own fields
    assert_eq!(s["member"]["kind"], "struct");
    assert_eq!(s["member"]["name"], "Item");
    assert_eq!(s["member"]["fields"][1][0], "qty");
    assert_eq!(t["inputs"]["items"]["start"], "[]");
    // rows as the editor writes them: `[Item: { name: …, qty: … }, …]`
    let rows = "[Item: { name: \"tea\", qty: 2 }, Item: { name: \"jam\", qty: 1 }]";
    let t = tree(&app, &mut sid, json!([["items", rows, "value"]]));
    assert!(t["refused"].is_null(), "{t}");
    assert_eq!(find(root(&t, "form"), "form.n").unwrap()["text"], "2");
    // more rows than the bound, or a member outside its set: not taken
    let four = "[Item: { name: \"a\", qty: 1 }, Item: { name: \"b\", qty: 1 }, Item: { name: \"c\", qty: 1 }, Item: { name: \"d\", qty: 1 }]";
    for bad in [four, "[Item: { name: \"a\", qty: 0 }]"] {
        let t = tree(&app, &mut sid, json!([["items", bad, "value"]]));
        assert!(t["refused"].is_string(), "{bad}: {t}");
    }
}

#[test]
fn a_choice_of_structs_picks_one_and_gives_its_fields() {
    let app = app();
    let mut sid = None;
    // `Circle | Square` with nothing that differs: the editor says so
    form(&app, &mut sid);
    let t = tree(&app, &mut sid, json!([]));
    let s = shape(&t, "shape");
    assert_eq!(s["kind"], "choice");
    let names: Vec<&str> = s["alts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Circle", "Square"]);
    assert_eq!(s["alts"][1]["fields"][0][0], "side");
    assert!(s["tell"].is_null(), "nothing tells them apart: {s}");
    // with a field that differs (the Inputs example), the choice starts at its first
    // alternative with that field written, and picking one narrows to that one
    let mut sid = None;
    let r = req(&app, &mut sid, "GET", "/api/example?id=inputs", &[]);
    let cells: Vec<String> = r["cells"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap().to_string())
        .collect();
    let ids: Vec<String> = (0..cells.len()).map(|k| format!("c{k}")).collect();
    let pairs: Vec<(&str, &str)> = ids
        .iter()
        .map(String::as_str)
        .zip(cells.iter().map(String::as_str))
        .collect();
    run(&app, &mut sid, &pairs);
    let t = tree(&app, &mut sid, json!([]));
    let s = shape(&t, "shape");
    assert_eq!(
        s["tell"],
        json!({ "field": "kind", "values": ["\"circle\"", "\"square\""] }),
        "{s}"
    );
    assert_eq!(
        s["alts"][0]["fields"].as_array().unwrap().len(),
        1,
        "the telling field is not edited"
    );
    assert_eq!(
        t["inputs"]["shape"]["start"],
        "Circle: { kind: \"circle\", r: 0f64 }"
    );
    // the choice editor writes the field with the one picked
    let t = tree(
        &app,
        &mut sid,
        json!([[
            "shape",
            "Square: { kind: \"square\", side: 2.0f64 }",
            "value"
        ]]),
    );
    assert!(t["refused"].is_null(), "{t}");
    let picked = find(root(&t, "shape"), "shape").unwrap();
    assert_eq!(
        picked["kind"], "struct",
        "one struct, not a choice: {picked}"
    );
    assert_eq!(
        find(picked, "shape.kind").unwrap()["text"],
        "\"square\""
    );
    assert_eq!(find(picked, "shape.side").unwrap()["text"], "2f64");
    // the order reads the one picked: a square's area
    assert_eq!(find(root(&t, "Order"), "Order.area").unwrap()["text"], "4f64");
}

#[test]
fn nested_struct_and_optional_inputs() {
    let app = app();
    let mut sid = None;
    form(&app, &mut sid);
    let t = tree(&app, &mut sid, json!([]));
    // a struct with fields nothing decides is not an input, nor are its fields: they are
    // not known, and show their sets
    assert!(t["inputs"].get("spot").is_none() && t["inputs"].get("spot.x").is_none(), "{t}");
    assert_eq!(find(root(&t, "form"), "form.spot.x").unwrap()["text"], "Int32");
    // `T | None`: a toggle, and the value's editor
    let s = shape(&t, "note");
    assert_eq!(s["kind"], "optional");
    assert_eq!(s["inner"]["set"], "Str");
    let t = tree(
        &app,
        &mut sid,
        json!([["note", "\"hi\"", "value"]]),
    );
    assert!(t["refused"].is_null(), "{t}");
    assert_eq!(find(root(&t, "form"), "form.note").unwrap()["text"], "\"hi\"");
}

#[test]
fn maps_and_sets_held_as_data_are_given_as_pairs_and_members() {
    let app = app();
    let mut sid = None;
    let src = form_with_maps();
    let r = run(&app, &mut sid, &[("1", &src)]);
    assert_eq!(r["results"][0]["error"], false, "{r}");
    let t = tree(&app, &mut sid, json!([]));
    // a map: name and value rows, each its own editor; it starts with no names
    let s = shape(&t, "prices");
    assert_eq!(s["kind"], "map", "{s}");
    assert_eq!(s["key"]["set"], "Str");
    assert_eq!(s["value"]["set"], "Int32");
    assert_eq!(
        t["inputs"]["prices"]["start"],
        "{ self[k for [k, v] in []]: v }"
    );
    // as the editor writes it
    let t = tree(
        &app,
        &mut sid,
        json!([[
            "prices",
            "{ self[k for [k, v] in [[\"tea\", 3], [\"jam\", 4]]]: v }",
            "value"
        ]]),
    );
    assert!(t["refused"].is_null(), "{t}");
    // a value outside the values' set: not taken
    let t = tree(
        &app,
        &mut sid,
        json!([[
            "prices",
            "{ self[k for [k, v] in [[\"tea\", 2.5f64]]]: v }",
            "value"
        ]]),
    );
    assert!(t["refused"].is_string(), "{t}");
    // a set held as data: member rows (the page refuses a member twice before sending)
    let mut sid = None;
    let src = "Seen[m for [m] in [[Str]; _]]: None;\nseen: Seen: {};\nvisits: { seen, count: 1 };";
    let r = run(&app, &mut sid, &[("1", src)]);
    assert_eq!(r["results"][0]["error"], false, "{r}");
    let t = tree(&app, &mut sid, json!([]));
    let s = shape(&t, "seen");
    assert_eq!(s["kind"], "set", "{s}");
    assert_eq!(s["member"]["set"], "Str");
    let t = tree(
        &app,
        &mut sid,
        json!([[
            "seen",
            "{ self[m for m in [\"ann\", \"bo\"]]: None }",
            "value"
        ]]),
    );
    assert!(t["refused"].is_null(), "{t}");
}

#[test]
fn a_map_given_a_name_twice_is_not_taken() {
    let app = app();
    let mut sid = None;
    let src = form_with_maps();
    let r = run(&app, &mut sid, &[("1", &src)]);
    assert_eq!(r["results"][0]["error"], false, "{r}");
    // a name given two different values is NotUnique, which is not a map: not taken
    let t = tree(
        &app,
        &mut sid,
        json!([[
            "prices",
            "{ self[k for [k, v] in [[\"tea\", 3], [\"tea\", 4]]]: v }",
            "value"
        ]]),
    );
    assert!(t["refused"].is_string(), "{t}");
}

#[test]
fn html_values_show_their_page_in_the_runtime_tree() {
    let app = app();
    let mut sid = None;
    let src = "w: \"a < b\";\nview: Html: f\"<p id=\\\"x\\\">{w}</p>\";";
    let r = run(&app, &mut sid, &[("1", src)]);
    assert_eq!(r["results"][0]["error"], false, "{r}");
    let t = tree(&app, &mut sid, json!([]));
    let v = root(&t, "view");
    // its `html`: the text in the hole escaped
    assert_eq!(v["html"], "<p id=\"x\">a &lt; b</p>", "{v}");
}

#[test]
fn plain_html_page_updates_within_a_small_worker_memory_limit() {
    // Exercise the actual worker path, including the automatic input defaults and tree
    // traversal used by the browser. Half the usual 1 GiB also leaves room for the
    // worker's 256 MiB reserved stack.
    let app = App::with_worker(
        Limits {
            memory: 512 << 20,
            ..Limits::default()
        },
        env!("CARGO_BIN_EXE_graph-web"),
    );
    let mut sid = None;
    let cells = graph_web::examples::example_cells("plain-page").unwrap();
    let pairs = [
        ("inputs", cells[0].as_str()),
        ("definition", cells[1].as_str()),
        ("preview", cells[2].as_str()),
    ];
    let r = run(&app, &mut sid, &pairs);
    assert!(r["error"].is_null(), "{r}");
    for result in r["results"].as_array().unwrap() {
        assert_eq!(result["error"], false, "{result}");
    }
    let initial = tree(&app, &mut sid, json!([]));
    assert!(initial["error"].is_null(), "{initial}");
    assert!(initial["inputs"]["name"].is_object());
    assert!(initial["inputs"]["count"].is_object());
    assert_eq!(
        initial["inputs"].as_object().unwrap().len(),
        2,
        "only page inputs should be editable: {initial}"
    );
    assert!(root(&initial, "page")["html"].is_null());
    for count in 0..12 {
        let t = tree(
            &app,
            &mut sid,
            json!([
                ["name", "\"Ada <b>& friends</b>\"", "value"],
                ["count", count.to_string(), "value"],
            ]),
        );
        assert!(t["error"].is_null(), "{t}");
        assert!(t["refused"].is_null(), "{t}");
        let preview = t["results"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == "preview")
            .unwrap();
        let html = preview["html"].as_str().unwrap();
        assert!(
            html.contains("Ada &lt;b&gt;&amp; friends&lt;/b&gt;"),
            "{html}"
        );
        assert!(
            html.contains(&format!("<output id=\"count\">{count}</output>")),
            "{html}"
        );
        assert!(
            html.contains(&format!("<output id=\"twice\">{}</output>", count * 2)),
            "{html}"
        );
    }
    let refused = tree(&app, &mut sid, json!([["count", "-1", "value"]]));
    assert!(refused["refused"].is_string(), "{refused}");
}

#[test]
fn vendored_libraries_are_served_locally_without_a_session() {
    let app = app();
    // (path, type, smallest and largest sane size in bytes, a text the file must hold)
    let js = "text/javascript; charset=utf-8";
    let _css = "text/css; charset=utf-8";
    let text = "text/plain; charset=utf-8";
    let files: [(&str, &str, usize, usize, &str); 9] = [
        (
            "codemirror/codemirror.min.js",
            js,
            200_000,
            600_000,
            "cm-editor",
        ),
        ("codemirror/LICENSE", text, 5_000, 60_000, "MIT"),
        (
            "dockview/dockview-core.min.js",
            js,
            300_000,
            1_000_000,
            "dockview-core",
        ),
        ("dockview/LICENSE.md", text, 500, 5_000, "MIT"),
        (
            "cytoscape/cytoscape.min.js",
            js,
            200_000,
            1_000_000,
            "cytoscape",
        ),
        (
            "cytoscape/LICENSE",
            text,
            500,
            5_000,
            "Cytoscape Consortium",
        ),
        ("elkjs/elk-api.js", js, 2_000, 50_000, "workerUrl"),
        (
            "elkjs/elk-worker.min.js",
            js,
            500_000,
            4_000_000,
            "org.eclipse.elk",
        ),
        (
            "elkjs/LICENSE.md",
            text,
            5_000,
            50_000,
            "Eclipse Public License",
        ),
    ];
    for (file, content_type, least, most, holds) in files {
        let response = call(&app, &mut None, "GET", &format!("/vendor/{file}"), &[]);
        assert_eq!(response.status, 200, "{file}");
        assert_eq!(response.content_type, content_type, "{file}");
        let n = response.body.len();
        assert!((least..=most).contains(&n), "{file}: {n} bytes");
        assert!(response.body.contains(holds), "{file}");
        assert!(response.set_session.is_none(), "{file}");
        // pinned files may be kept by the browser; the page and the answers may not
        let head = String::from_utf8_lossy(&response.to_bytes()[..400.min(n)]).to_string();
        assert!(
            head.contains("Cache-Control: public, max-age=86400"),
            "{file}: {head}"
        );
    }
    // everything the server serves under /vendor/ is in the list above
    assert_eq!(graph_web::VENDOR.len(), files.len());
    for path in [
        "/vendor/dockview/missing",
        "/vendor/cytoscape/README.md",
        "/vendor/elkjs/../lib.rs",
        "/vendor/",
    ] {
        assert_eq!(
            call(&app, &mut None, "GET", path, &[]).status,
            404,
            "{path}"
        );
    }
    let page = call(&app, &mut None, "GET", "/", &[]);
    assert!(String::from_utf8_lossy(&page.to_bytes()).contains("Cache-Control: no-store"));
}

#[test]
fn the_page_loads_every_script_it_names_from_this_server() {
    // every `src=` and `href=` of the page is a path served here: no CDN, works offline
    let app = app();
    let page = graph_web::PAGE;
    let mut found = 0;
    for attr in ["src=\"", "href=\""] {
        for (k, _) in page.match_indices(attr) {
            let rest = &page[k + attr.len()..];
            let url = &rest[..rest.find('"').unwrap()];
            if url.starts_with("data:") || url.starts_with('#') || url.starts_with("${") {
                continue;
            }
            assert!(
                url.starts_with('/'),
                "the page names {url}, not on this server"
            );
            let path = url.split('?').next().unwrap();
            if path.starts_with("/assistant.") {
                // answered by `Assistant::handle` (tests/assistant.rs)
                continue;
            }
            assert_eq!(call(&app, &mut None, "GET", path, &[]).status, 200, "{url}");
            found += 1;
        }
    }
    for lib in ["codemirror.min.js", "dockview-core.min.js", "cytoscape.min.js", "elk-api.js"] {
        assert!(page.contains(lib), "{lib}");
    }
    // the layout worker is started from the page's script, not a tag
    assert!(page.contains("/vendor/elkjs/elk-worker.min.js"));
    assert!(found >= 3, "{found}");
}

#[test]
fn an_impossible_question_does_not_break_runtime_or_other_previews() {
    let app = app();
    let mut sid = None;
    let cells = graph_web::examples::example_cells("plain-page").unwrap();
    run(
        &app,
        &mut sid,
        &[
            ("inputs", &cells[0]),
            ("definition", &cells[1]),
            ("preview", "page.html"),
            ("bad", "never"),
        ],
    );
    let t = tree(&app, &mut sid, json!([["name", "Ann", "Str"], ["count", "3", "value"]]));
    assert!(t["error"].is_null(), "{t}");
    assert_eq!(find(root(&t, "page"), "page.twice").unwrap()["text"], "6");
    let preview = t["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == "preview")
        .unwrap();
    assert!(preview["html"]
        .as_str()
        .unwrap()
        .contains("<output id=\"twice\">6</output>"));
}

#[test]
fn a_name_that_is_still_a_set_is_an_input_of_the_values_view() {
    let app = app();
    let mut sid = None;
    run(
        &app,
        &mut sid,
        &[
            ("1", "age: Int32: >= 18;"),
            ("2", "age + 1"),
            ("3", "kind: \"x\";"),
        ],
    );
    // `age` could start at the least value it can be; until it is given, the question waits
    let t = tree(&app, &mut sid, json!([]));
    let age = root(&t, "age");
    assert_eq!(age["input"]["start"], "18", "{age}");
    assert!(
        root(&t, "kind").get("input").is_none(),
        "a known value is not an input"
    );
    let answer = |t: &Value| {
        t["results"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == "2")
            .unwrap()["output"]
            .clone()
    };
    assert!(answer(&t).as_str().unwrap().contains("E-MANY-VALUES"), "{t}");
    // given whole, with a statement of its own
    let t = tree(&app, &mut sid, json!([["age", "40", "Int32"]]));
    assert_eq!(answer(&t), "41");
    assert_eq!(root(&t, "age")["input"]["given"], "40");
    // a value outside its set is not taken
    let t = tree(&app, &mut sid, json!([["age", "3", "Int32"]]));
    assert!(t["refused"].is_string(), "{t}");
    assert!(answer(&t).as_str().unwrap().contains("E-MANY-VALUES"), "{t}");
}

/// A cell's result carries the value's own `display` and `repr` (read as fields, for the
/// output's Display and Repr tabs), each only when it is a text other than the view.
#[test]
fn a_value_s_display_and_repr_come_with_its_result() {
    let app = app();
    let mut sid = None;
    let r = run(
        &app,
        &mut sid,
        &[
            ("1", r#"pt: { x: 1, display: "the point 1", repr: "Pt(1)" }"#),
            ("2", "n: 42"),
            ("3", "s: \"hi\""),
        ],
    );
    let views = |id: &str| {
        r["results"].as_array().unwrap().iter().find(|x| x["id"] == id).unwrap()["views"].clone()
    };
    assert_eq!(views("1"), json!([["Display", "the point 1"], ["Repr", "Pt(1)"]]));
    // a number's display and repr are its view: nothing more to show
    assert_eq!(views("2"), Value::Null);
    // a text's display is the text itself, its repr its view
    assert_eq!(views("3"), json!([["Display", "hi"]]));
}

/// A cell's warnings are told in its output, and a `// silence:` comment at the end of a line
/// silences them there (book: When a program does not build, "Silencing a warning").
#[test]
fn a_cells_warnings_and_silence_comments() {
    use graph_web::notebook::{run, Cell};
    let cell = |id: &str, code: &str| Cell { id: id.into(), code: code.into() };
    let r = run(
        "",
        vec![
            cell("a", "low: 3;"),
            cell("b", "x: match [5] { [low..] => 1, _ => 0 };"),
            cell("c", "y: match [5] { [low..] => 1, _ => 0 };  // silence: W-RANGE-MEMBER\ny"),
            cell("d", "T: {\n    z: match [5] { [low..] => 1, _ => 0 },  // silence: W-RANGE-MEMBER\n};"),
            cell("e", "match [5] { [low..] => 1, _ => 0 }"),
            cell("f", "w: 4;  // silence: W-UNUSED"),
        ],
    );
    let out = |id: &str| r.results.iter().find(|c| c.id == id).map(|c| c.output.clone()).unwrap();
    assert_eq!(out("a"), "");
    assert!(out("b").starts_with("warning W-RANGE-MEMBER: `low..` here is one member"), "{}", out("b"));
    assert_eq!(out("c"), "1");
    assert_eq!(out("d"), "");
    let e = out("e");
    assert!(e.starts_with("1\nwarning W-RANGE-MEMBER"), "{e}");
    assert!(out("f").starts_with("warning W-SILENCE-UNUSED: `W-UNUSED` is not given on this line"), "{}", out("f"));
    assert!(r.results.iter().all(|c| !c.error));
}
