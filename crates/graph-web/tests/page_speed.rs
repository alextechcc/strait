//! The reactive page (book section 15) in the web REPL within the REPL's own limits: each
//! request's compile runs in a child process capped at the server's memory (1 GiB of
//! address space) and killed after its time limit.
//!
//! The page once ran out of both: given a comment of 166 characters, the notebook took 77 s
//! and 7.4 GiB in a release build (the HTML is worked out when compiling, with the library's
//! written `replace`, `split` and `join`, and a list was checked against the set of lists again at
//! every step, its `enumerated` worked out each time); the Runtime pane took 10 s and
//! 570 MiB with no input given (a field whose working out failed was worked out again at
//! every place that asked, so a chain of such fields was worked out 3^n times). Now: 0.7 s
//! and 190 MiB, 0.5 s and 100 MiB.

use graph_web::examples::example_cells;
use graph_web::{App, Limits, Request};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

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

/// One request, with how long it took.
fn req(
    app: &App,
    sid: &mut Option<String>,
    method: &str,
    path: &str,
    body: &str,
) -> (Value, Duration) {
    let (path, query) = match path.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (path.to_string(), String::new()),
    };
    let t = Instant::now();
    let r = app.handle(&Request {
        method: method.into(),
        path,
        query,
        body: body.into(),
        session: sid.clone(),
        client: None,
    });
    let took = t.elapsed();
    if let Some(s) = r.set_session {
        *sid = Some(s);
    }
    assert_eq!(r.status, 200, "{}", r.body);
    (serde_json::from_str(&r.body).expect("json"), took)
}

const LONG: &str = "This is a longer comment, with some words in it to see how the page copes with it. This is a longer comment, with some words in it to see how the page copes with it. ";

#[test]
fn the_reactive_page_runs_in_the_web_repl_within_its_limits() {
    // the server's own limits; a debug build is slower than the server's, so the budget
    // for each request is the server's time limit, and well under it here
    let limits = Limits::default();
    let budget = Duration::from_secs(10);
    let app = App::with_worker(limits, env!("CARGO_BIN_EXE_graph-web"));
    let mut sid = None;
    let mut cells: Vec<Value> = example_cells("page")
        .expect("the example")
        .into_iter()
        .enumerate()
        .map(|(i, code)| json!({ "id": format!("c{i}"), "code": code }))
        .collect();
    let users = r#"[["u1", "Ann"], ["u2", "Bo"], ["u3", "Cy"]]"#;
    let comments = format!(r#"[["u2", "{LONG}"], ["u9", "Who? <b>bold</b> & more"]]"#);
    cells.push(json!({
        "id": "ask",
        "code": format!("p: page & {{ users: {users}, comments: {comments}, selected: \"u1\" }};\np.html"),
    }));

    // the notebook: every cell, and the page's HTML
    let body = format!("cells={}", enc(&Value::Array(cells).to_string()));
    let (r, took) = req(&app, &mut sid, "POST", "/api/notebook", &body);
    assert!(r.get("error").is_none(), "{r}");
    let results = r["results"].as_array().unwrap();
    for x in results {
        assert_eq!(x["error"], false, "{x}");
    }
    let html = results.last().unwrap()["output"].as_str().unwrap();
    assert!(html.contains("<main><header>Signed in as"), "{html}");
    assert!(took < budget, "the notebook took {took:?}");

    // the Runtime pane, with nothing given, then with the page's inputs given
    let (r, took) = req(&app, &mut sid, "GET", "/api/tree?given=%5B%5D", "");
    assert!(r.get("error").is_none(), "{r}");
    assert!(took < budget, "the Runtime pane took {took:?}");
    let given = json!([
        ["page.users", users, "value"],
        ["page.comments", comments, "value"],
        ["page.selected", "u1", "Str"],
    ]);
    let (r, took) = req(
        &app,
        &mut sid,
        "GET",
        &format!("/api/tree?given={}", enc(&given.to_string())),
        "",
    );
    assert!(r.get("error").is_none(), "{r}");
    assert!(r["refused"].is_null(), "{r}");
    assert!(
        took < budget,
        "the Runtime pane with the inputs given took {took:?}"
    );

    // the Rust pane
    let (r, took) = req(&app, &mut sid, "GET", "/api/rust", "");
    assert!(r.get("error").is_none(), "{r}");
    assert!(
        r["rust"].as_str().unwrap().contains("pub struct Page"),
        "{r}"
    );
    assert!(took < budget, "the Rust pane took {took:?}");
}
