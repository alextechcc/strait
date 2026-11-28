//! "waiting for its inputs": a cell waits only for inputs it follows from, says which, and
//! stops waiting when they are given the way the Inputs pane gives them (values in the
//! JSON form of an editor, every input at once, some of them refused).

use graph_web::{App, Limits, Request};
use serde_json::{json, Value};

fn app() -> App {
    App::with_worker(Limits::default(), env!("CARGO_BIN_EXE_graph-web"))
}

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

fn req(app: &App, sid: &mut Option<String>, method: &str, path: &str, body: &str) -> Value {
    let (path, query) = match path.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (path.to_string(), String::new()),
    };
    let r = app.handle(&Request { method: method.into(), path, query, body: body.into(), session: sid.clone(), client: None });
    if let Some(s) = &r.set_session {
        *sid = Some(s.clone());
    }
    assert_eq!(r.status, 200, "{}", r.body);
    serde_json::from_str(&r.body).expect("json")
}

/// A notebook of these cells (`(id, code)`), run.
fn notebook(app: &App, cells: &[(&str, &str)]) -> Option<String> {
    let mut sid = None;
    let cells: Vec<Value> = cells.iter().map(|(id, code)| json!({ "id": id, "code": code })).collect();
    req(app, &mut sid, "POST", "/api/notebook", &format!("cells={}", enc(&json!(cells).to_string())));
    sid
}

fn tree(app: &App, sid: &mut Option<String>, given: Value) -> Value {
    req(app, sid, "GET", &format!("/api/tree?given={}", enc(&given.to_string())), "")
}

fn result(t: &Value, id: &str) -> Value {
    t["results"].as_array().unwrap().iter().find(|x| x["id"] == id).cloned().unwrap_or(Value::Null)
}

fn waits(t: &Value, id: &str) -> bool {
    result(t, id)["output"].as_str().is_some_and(|o| o.starts_with("error E-NOT-KNOWN"))
}

/// The inputs a waiting cell names.
fn waits_for(t: &Value, id: &str) -> Vec<String> {
    result(t, id)["waits_for"]
        .as_array()
        .map(|a| a.iter().map(|x| x[0].as_str().unwrap().to_string()).collect())
        .unwrap_or_default()
}

#[test]
fn every_input_not_taken_is_said_and_a_cell_names_what_it_waits_for() {
    let app = app();
    let mut sid = notebook(
        &app,
        &[
            ("ins", "low: Int32: > 0;\ncode: Str: r\"[A-Z]{3}\";\nnote: Str;"),
            ("both", "pair: { code, low, twice: low * 2 }"),
            ("one", "tail: { note, n: 1 }"),
        ],
    );
    // nothing given: each cell waits for the inputs it follows from, and only those
    let t = tree(&app, &mut sid, json!([]));
    assert!(waits(&t, "both") && waits(&t, "one"), "{t}");
    assert_eq!(waits_for(&t, "both"), ["low", "code"], "{t}");
    assert_eq!(waits_for(&t, "one"), ["note"], "{t}");
    assert_eq!(result(&t, "both")["waits_for"][0][1], Value::Null, "not given: {t}");
    // every input given at once as the pane gives them, at their Rust `Default`s: two are
    // refused, and both are said (not only the last), each with the value and its set
    let t = tree(&app, &mut sid, json!([["low", 0, "ui"], ["code", "", "ui"], ["note", "", "ui"]]));
    let refusals = t["refusals"].as_array().unwrap();
    let why = |p: &str| refusals.iter().find(|r| r[0] == p).map(|r| r[1].as_str().unwrap().to_string());
    assert_eq!(refusals.len(), 2, "{t}");
    assert!(why("low").is_some_and(|w| w.contains("`0`") && w.contains("> 0")), "{t}");
    assert!(why("code").is_some_and(|w| w.contains("[A-Z]{3}")), "{t}");
    assert_eq!(waits_for(&t, "both"), ["low", "code"], "{t}");
    assert!(result(&t, "both")["waits_for"][0][1].as_str().is_some_and(|w| w.contains("`0`")), "the reason: {t}");
    assert!(!waits(&t, "one"), "the one taken is taken: {t}");
    // one put right: the other is still said, though it is not the one given last
    let t = tree(&app, &mut sid, json!([["low", 0, "ui"], ["note", "", "ui"], ["code", "ABC", "ui"]]));
    assert_eq!(t["refusals"].as_array().unwrap().len(), 1, "{t}");
    assert_eq!(t["refusals"][0][0], "low", "{t}");
    assert_eq!(waits_for(&t, "both"), ["low"], "{t}");
    // both right: nothing waits, nothing is refused
    let t = tree(&app, &mut sid, json!([["low", 7, "ui"], ["note", "", "ui"], ["code", "ABC", "ui"]]));
    assert_eq!(t["refusals"], json!([]), "{t}");
    assert!(result(&t, "both")["output"].as_str().unwrap().contains("twice: 14"), "{t}");
    assert!(result(&t, "both").get("waits_for").is_none(), "{t}");
}

#[test]
fn a_field_spelt_like_a_name_that_follows_from_an_input_is_not_that_name() {
    // `Card` has a field `shown`, and the program a name `shown` that follows from the
    // input: `Card` is a definition all the same, and shows its set whatever is given
    let app = app();
    let mut sid = notebook(
        &app,
        &[
            ("in", "who: Str;"),
            ("def", "Card: { name: Str, shown: f\"<{name}>\", view: { body: shown } }"),
            ("nested", "Wrap: { class: Str, inner: { class, n: 1 } }"),
            ("use", "shown: (Card: { name: who }).view"),
        ],
    );
    for given in [json!([]), json!([["who", "ann", "ui"]])] {
        let t = tree(&app, &mut sid, given.clone());
        for id in ["def", "nested"] {
            assert!(!waits(&t, id), "{id} waits, given {given}: {t}");
            assert_eq!(result(&t, id)["error"], false, "{id}, given {given}: {t}");
        }
    }
    let t = tree(&app, &mut sid, json!([]));
    assert!(waits(&t, "use"), "{t}");
    assert_eq!(waits_for(&t, "use"), ["who"], "{t}");
    let t = tree(&app, &mut sid, json!([["who", "ann", "ui"]]));
    assert!(!waits(&t, "use"), "{t}");
}

#[test]
fn rows_of_a_list_of_pairs_are_taken_as_the_editor_sends_them() {
    // `[Str, Int32]` is a list of two places: its editor is one box for each, and a row is
    // sent as `["a", 1]` (the form Rust's `(String, i32)` has too)
    let app = app();
    let mut sid = notebook(
        &app,
        &[
            ("in", "users: [[Str, Int32]; _];"),
            ("count", "n: users.len"),
            ("first", "top: { users, n: users.len }"),
        ],
    );
    let t = tree(&app, &mut sid, json!([]));
    assert_eq!(
        t["inputs"]["users"]["ui"],
        json!({ "kind": "list", "min": null, "max": null, "item": { "kind": "tuple", "items": [
            { "kind": "str", "pattern": null }, { "kind": "int", "type": "Int32", "min": "-2147483648", "max": "2147483647" } ] } }),
        "{t}"
    );
    assert!(waits(&t, "count"), "{t}");
    let t = tree(&app, &mut sid, json!([["users", [["a", 1], ["b", 2]], "ui"]]));
    assert_eq!(t["refused"], Value::Null, "{t}");
    assert_eq!(t["given"][0][1], "[[\"a\", 1], [\"b\", 2]]", "{t}");
    assert_eq!(result(&t, "count")["output"], "2", "{t}");
    assert!(!waits(&t, "first"), "{t}");
    // a row with a place missing is not taken, and says which
    let t = tree(&app, &mut sid, json!([["users", [["a"]], "ui"]]));
    assert!(t["refused"].as_str().is_some_and(|w| w.contains("member 1")), "{t}");
    assert_eq!(t["refusals"][0][0], "users", "{t}");
}

/// An example's cells and tabs, run as the page runs them.
fn example(app: &App, id: &str) -> (Option<String>, Vec<(String, String)>) {
    let mut sid = None;
    let ex = req(app, &mut sid, "GET", &format!("/api/example?id={id}"), "");
    let cells: Vec<(String, String)> = ex["notebook"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["type"] != "markdown")
        .enumerate()
        .map(|(i, c)| (format!("c{i}"), c["code"].as_str().unwrap().to_string()))
        .collect();
    let tabs: Vec<Value> = ex["tabs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            let cs: Vec<Value> = t["cells"].as_array().unwrap().iter().enumerate().map(|(k, c)| json!({ "id": format!("{}{k}", t["name"].as_str().unwrap()), "code": c })).collect();
            json!({ "name": t["name"], "cells": cs })
        })
        .collect();
    let sent: Vec<Value> = cells.iter().map(|(id, code)| json!({ "id": id, "code": code })).collect();
    let r = req(app, &mut sid, "POST", "/api/notebook", &format!("cells={}&tabs={}", enc(&json!(sent).to_string()), enc(&json!(tabs).to_string())));
    assert!(r["error"].is_null(), "{r}");
    (sid, cells)
}

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    use super::*;

    #[test]
    #[ignore = "slow: the full tier"]
    fn the_page_example_waits_for_nothing_once_its_inputs_are_given() {
        let app = app();
        let (mut sid, cells) = example(&app, "page");
        let code = |id: &str| cells.iter().find(|(i, _)| i == id).map(|(_, c)| c.clone()).unwrap_or_default();
        // before: only what is made from the inputs waits (the components are definitions),
        // and says for which
        let t = tree(&app, &mut sid, json!([]));
        let waiting: Vec<String> = cells.iter().filter(|(id, _)| waits(&t, id)).map(|(id, _)| id.clone()).collect();
        assert!(!waiting.is_empty(), "{t}");
        for id in &waiting {
            let c = code(id);
            assert!(c.contains("page"), "a definition waits: {c}");
            assert!(!waits_for(&t, id).is_empty(), "{c}: {t}");
        }
        // the inputs as the pane's editors send them: the users as rows of an id and a name,
        // the comments as rows of an author's id and the words, an id. The users and the
        // comments are sets of structs with a set of their own in them, so their editors are
        // the flow's (`/api/flow`), and the cells are given what the flow wrote in the language
        // (as the page does, `mergedGiven`); the id is given as its editor sends it.
        let ui = json!([["users", [["u1", "Ann"], ["u2", "Bo"]], "ui"], ["selected", "u1", "ui"], ["comments", [{ "author": "u2", "words": "hello" }], "ui"]]);
        let f = req(&app, &mut sid, "POST", "/api/flow", &format!("given={}", enc(&ui.to_string())));
        assert!(f["error"].is_null(), "{f}");
        let t = tree(&app, &mut sid, json!([]));
        let given: Vec<Value> = ui
            .as_array()
            .unwrap()
            .iter()
            .map(|g| {
                let p = g[0].as_str().unwrap();
                if !t["inputs"][p]["ui"].is_null() {
                    return g.clone();
                }
                let i = f["inputs"].as_array().unwrap().iter().find(|i| i["path"] == p).unwrap_or_else(|| panic!("no input {p}: {f}"));
                assert!(i["refusal"].is_null(), "{p}: {i}");
                json!([p, i["text"], "value"])
            })
            .collect();
        let t = tree(&app, &mut sid, json!(given));
        assert_eq!(t["refusals"], json!([]), "{t}");
        assert_eq!(t["given"].as_array().unwrap().len(), 3, "{t}");
        for (id, c) in &cells {
            assert!(!waits(&t, id), "still waits: {c}\n{}", result(&t, id));
        }
        let shown = cells.iter().find(|(_, c)| c.starts_with("shown:")).unwrap().0.clone();
        let html = result(&t, &shown)["html"].as_str().unwrap_or_default().to_string();
        assert!(html.contains("<li><span class=\"user\">Bo</span>hello</li>"), "{html}");
        // an id that is no user's is refused, and said (`selected` is one of the users' ids)
        let mut wrong = given.clone();
        wrong.retain(|g| g[0] != "selected");
        wrong.push(json!(["selected", "\"u7\"", "value"]));
        let t = tree(&app, &mut sid, json!(wrong));
        assert_eq!(t["refusals"][0][0], "selected", "{t}");
    }
}

#[test]
fn the_inputs_example_says_what_is_missing_until_everything_is_given() {
    let app = app();
    let (mut sid, cells) = example(&app, "inputs");
    let order = cells.iter().find(|(_, c)| c.starts_with("export Order:")).unwrap().0.clone();
    let label = cells.iter().find(|(_, c)| c.starts_with("label:")).unwrap().0.clone();
    // as the pane starts: `number` and `code` at their Rust `Default`s are refused, both said
    let start = json!([["number", 0, "ui"], ["code", "", "ui"], ["note", null, "ui"], ["size", "Small", "ui"],
        ["shape", { "Circle": { "r": 0 } }, "ui"], ["prices", [], "ui"], ["rush", false, "ui"], ["items", [], "ui"]]);
    let t = tree(&app, &mut sid, start);
    let refused: Vec<&str> = t["refusals"].as_array().unwrap().iter().map(|r| r[0].as_str().unwrap()).collect();
    assert_eq!(refused, ["number", "code"], "{t}");
    assert!(waits(&t, &label) && waits_for(&t, &label).contains(&"code".to_string()), "{t}");
    // everything given, with a row in each list
    let all = json!([["number", 5, "ui"], ["code", "ABC", "ui"], ["note", { "some": "x" }, "ui"], ["size", "Large", "ui"],
        ["shape", { "Square": { "side": 2 } }, "ui"], ["prices", [["tea", 3]], "ui"], ["rush", true, "ui"],
        ["items", [{ "name": "pen", "qty": 2 }], "ui"]]);
    let t = tree(&app, &mut sid, all);
    assert_eq!(t["refusals"], json!([]), "{t}");
    assert!(!waits(&t, &order) && !waits(&t, &label), "{t}");
    assert_eq!(result(&t, &label)["output"], "\"ABC x1\"", "{t}");
}

#[test]
fn a_question_about_a_definition_waits_for_no_input() {
    // `Room.area` is not one value, and no input would make it one: it shows what the
    // notebook showed, as a definition does; a question that uses an input waits for it
    let app = app();
    let mut sid = notebook(
        &app,
        &[
            ("def", "Room: { w: Int32, h: Int32, area: w * h };\nkitchen: Room: { w: 3 };\nn: Int32;"),
            ("q1", "Room.area"),
            ("q2", "kitchen.area"),
            ("q3", "n + 1"),
        ],
    );
    let r = req(&app, &mut sid, "GET", "/api/notebook", "");
    let before = |id: &str| r["results"].as_array().unwrap().iter().find(|x| x["id"] == id).unwrap()["output"].clone();
    for given in [json!([]), json!([["n", 4, "ui"]])] {
        let t = tree(&app, &mut sid, given.clone());
        for id in ["q1", "q2"] {
            assert!(!waits(&t, id), "{id} waits, given {given}: {t}");
            assert_eq!(result(&t, id)["output"], before(id), "{id}, given {given}");
        }
    }
    let t = tree(&app, &mut sid, json!([]));
    assert!(waits(&t, "q3"), "{t}");
    assert_eq!(waits_for(&t, "q3"), ["n"], "{t}");
    let t = tree(&app, &mut sid, json!([["n", 4, "ui"]]));
    assert_eq!(result(&t, "q3")["output"], "5", "{t}");
}
