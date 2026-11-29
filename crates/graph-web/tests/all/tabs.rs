//! Tabs: a notebook holds files as tabs, and `include "name.graph";` in a cell reads the tab
//! of that name. An example that includes files opens a tab for each (and for what those
//! include).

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
    let (path, query) = match path.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (path.to_string(), String::new()),
    };
    let r = app.handle(&Request {
        method: method.into(),
        path,
        query,
        body: body.into(),
        session: sid.clone(),
        client: None,
    });
    if let Some(s) = &r.set_session {
        *sid = Some(s.clone());
    }
    assert_eq!(r.status, 200, "{}", r.body);
    serde_json::from_str(&r.body).expect("json")
}

fn notebook(app: &App, sid: &mut Option<String>, cells: Value, tabs: Value) -> Value {
    req(
        app,
        sid,
        "POST",
        "/api/notebook",
        &format!("cells={}&tabs={}", enc(&cells.to_string()), enc(&tabs.to_string())),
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
fn an_include_reads_the_tab_of_its_name() {
    let app = App::with_worker(Limits::default(), env!("CARGO_BIN_EXE_graph-web"));
    let mut sid = None;
    let tabs = json!([
        { "name": "shapes.graph", "cells": [
            { "id": "s1", "code": "include \"sizes.graph\";\nSquare: { side: Int32, area: side * side };" },
        ] },
        { "name": "sizes.graph", "cells": [{ "id": "z1", "code": "big: 10;" }] },
    ]);
    let cells = json!([
        { "id": "a", "code": "include \"shapes.graph\";" },
        { "id": "b", "code": "(Square: { side: 3 }).area" },
    ]);
    let r = notebook(&app, &mut sid, cells.clone(), tabs);
    assert_eq!(out(&r, "b"), "9", "{r}");
    // the tabs stay with the notebook
    let n = req(&app, &mut sid, "GET", "/api/notebook", "");
    assert_eq!(n["tabs"][0]["name"], "shapes.graph");
    // an edit of a tab is what the notebook includes
    let tabs = json!([
        { "name": "shapes.graph", "cells": [
            { "id": "s1", "code": "Square: { side: Int32, area: side * side * 2 };" },
        ] },
    ]);
    let r = notebook(&app, &mut sid, cells.clone(), tabs);
    assert_eq!(out(&r, "b"), "18", "{r}");
    // a name a tab defines is shown in that tab's cell
    let t = req(&app, &mut sid, "GET", "/api/tree?given=%5B%5D", "");
    assert_eq!(t["cells"]["Square"], "s1", "{t}");
    // a tab not there: the include says so
    let r = notebook(&app, &mut sid, cells, json!([]));
    assert!(out(&r, "a").contains("error"), "{r}");
    // a tab is named as a file is
    let r = notebook(&app, &mut sid, json!([]), json!([{ "name": "../x", "cells": [] }]));
    assert!(r["error"].as_str().unwrap().contains("named as a file"), "{r}");
}

#[test]
fn an_example_opens_a_tab_for_each_file_it_includes() {
    let app = App::with_worker(Limits::default(), env!("CARGO_BIN_EXE_graph-web"));
    let names = |id: &str| -> Vec<String> {
        let r = req(&app, &mut None, "GET", &format!("/api/example?id={id}"), "");
        r["tabs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(names("page"), ["html.graph"]);
    assert_eq!(names("trip"), ["units.graph"]);
    // a file that is only a part of the example (pace.graph) is in its cells; the library it
    // includes is a tab
    assert_eq!(names("units"), ["units.graph"]);
    assert!(names("hello").is_empty());
    let r = req(&app, &mut None, "GET", "/api/example?id=units", "");
    let all: String = r["cells"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(!all.contains("pace.graph"), "{all}");
    assert!(all.contains("include \"units.graph\";"), "{all}");
    assert!(all.contains("pace: {") && all.contains("distance: Kilometres"), "{all}");
    // with its tabs, the example builds
    let mut sid = None;
    let cells: Vec<Value> = r["cells"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(k, c)| json!({ "id": format!("c{k}"), "code": c }))
        .collect();
    let tabs: Vec<Value> = r["tabs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            json!({ "name": t["name"], "cells": t["cells"].as_array().unwrap().iter().enumerate()
                .map(|(k, c)| json!({ "id": format!("{}{k}", t["name"].as_str().unwrap()), "code": c })).collect::<Vec<_>>() })
        })
        .collect();
    let r = notebook(&app, &mut sid, json!(cells), json!(tabs));
    for x in r["results"].as_array().unwrap() {
        assert_eq!(x["error"], false, "{x}");
    }
}

/// The tab named `tuning.graph` is the program's tuning file (book, "A tuning file"): the
/// root reads it as more statements of the program, so it narrows the cells' own `App`.
#[test]
fn the_tab_named_tuning_graph_is_the_programs_tuning_file() {
    let app = App::with_worker(Limits::default(), env!("CARGO_BIN_EXE_graph-web"));
    let mut sid = None;
    let cells = json!([
        { "id": "a", "code": "App: { n: Int32, double: n * 2 };" },
        { "id": "b", "code": "tuned" },
        { "id": "c", "code": "(App: { n: 4 }).double" },
    ]);
    let tabs = json!([
        { "name": "tuning.graph", "cells": [{ "id": "t1", "code": "App.build.memoize: Recomputed;\ntuned: true;" }] },
    ]);
    let r = notebook(&app, &mut sid, cells.clone(), tabs);
    // its statements are the program's (a setting said by a path is said about the name,
    // question 117, and is not read back as a field)
    assert_eq!(out(&r, "b"), "true", "{r}");
    assert_eq!(out(&r, "c"), "8", "{r}");
    // with no such tab, nothing says `tuned`
    let r = notebook(&app, &mut sid, cells, json!([]));
    assert!(out(&r, "b").contains("error"), "{r}");
}
