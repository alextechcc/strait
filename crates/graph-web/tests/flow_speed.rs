//! How long the Runner tab's questions take on every example of the Examples menu: the
//! `flow` job (`/api/flow`, asked on every edit, with nothing given and with a value given),
//! `/api/tree`, and the runner's Rust (`/api/runner`, not built). The live server gives a
//! job up after 15 s; the tab is asked on every edit, so each must be well under that. The
//! budget is for a release build (`cargo test --release`); a debug build is given ten times
//! as long. `FLOW_SPEED=1` prints every time.

use graph_web::examples::{example_notebook, EXAMPLES};
use graph_web::{App, Limits, Request};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn req(app: &App, sid: &mut Option<String>, method: &str, path: &str, body: &str) -> (Value, Duration) {
    let t = Instant::now();
    let r = app.handle(&Request { method: method.into(), path: path.into(), query: String::new(), body: body.into(), session: sid.clone(), client: None });
    let took = t.elapsed();
    if let Some(s) = r.set_session {
        *sid = Some(s);
    }
    assert_eq!(r.status, 200, "{}", r.body);
    (serde_json::from_str(&r.body).expect("json"), took)
}

/// The budget of one request, in a release build.
const BUDGET: Duration = Duration::from_millis(1500);

#[test]
fn the_runner_tabs_questions_are_quick_on_every_example() {
    let app = App::with_worker(Limits { timeout: Duration::from_secs(120), ..Limits::default() }, env!("CARGO_BIN_EXE_graph-web"));
    let budget = if cfg!(debug_assertions) { BUDGET * 10 } else { BUDGET };
    let show = std::env::var("FLOW_SPEED").is_ok();
    let mut slow = Vec::new();
    for ex in EXAMPLES {
        let cells = example_notebook(ex.id).expect("its cells");
        let sent: Vec<Value> = cells
            .iter()
            .enumerate()
            .map(|(k, c)| if c.markdown { json!({ "id": format!("c{k}"), "code": c.code, "type": "markdown" }) } else { json!({ "id": format!("c{k}"), "code": c.code }) })
            .collect();
        let mut sid = None;
        let (_, t_nb) = req(&app, &mut sid, "POST", "/api/notebook", &format!("cells={}", enc(&Value::Array(sent).to_string())));
        let (r, t_runner) = req(&app, &mut sid, "POST", "/api/runner", "build=0");
        let (f, t_flow) = req(&app, &mut sid, "POST", "/api/flow", "given=%5B%5D");
        assert!(f["error"].is_null(), "{}: {f}", ex.id);
        // a value given to the first input that has a start
        let first = f["inputs"].as_array().into_iter().flatten().find(|i| i["start"].is_array());
        let given = first.map(|i| json!([[i["path"], i["start"][0], "ui"]])).unwrap_or(json!([]));
        let (f2, t_flow2) = req(&app, &mut sid, "POST", "/api/flow", &format!("given={}", enc(&given.to_string())));
        assert!(f2["error"].is_null(), "{}: {f2}", ex.id);
        let (_, t_tree) = req(&app, &mut sid, "GET", "/api/tree", "");
        let row = format!(
            "{:<11} notebook {:>6} ms  runner {:>6} ms  flow {:>6} ms  flow given {:>6} ms  tree {:>6} ms  ({} inputs, {} structs)",
            ex.id,
            t_nb.as_millis(),
            t_runner.as_millis(),
            t_flow.as_millis(),
            t_flow2.as_millis(),
            t_tree.as_millis(),
            f["inputs"].as_array().map_or(0, Vec::len),
            f["structs"].as_array().map_or(0, Vec::len),
        );
        if show {
            eprintln!("{row}");
        }
        let _ = r;
        for (what, t) in [("runner", t_runner), ("flow", t_flow), ("flow given", t_flow2), ("tree", t_tree)] {
            if t > budget {
                slow.push(format!("{} {what}: {} ms", ex.id, t.as_millis()));
            }
        }
    }
    assert!(slow.is_empty(), "over {} ms: {slow:?}", budget.as_millis());
}
