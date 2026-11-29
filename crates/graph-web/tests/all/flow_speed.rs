//! How long the Runner tab's questions take on every example of the Examples menu: the
//! `flow` job (`/api/flow`, asked on every edit, with nothing given and with a value given),
//! `/api/tree`, and the runner's Rust (`/api/runner`, not built). The live server gives a
//! job up after 15 s. The first questions of a program (its runner's Rust, its first `flow`)
//! are given 5 s; the `flow` asked again on each edit of a value, 1 s: what stays while the
//! program does is kept by the server (`known`). The budgets are for a release build
//! (`cargo test --release`); a debug build is given ten times as long. `FLOW_SPEED=1` prints
//! every time.
//!
//! In a release build, before: sensor's runner 5.8 s, page's flow 4.3 s on each edit,
//! todomvc's flow ran out of the worker's memory (1 GiB); after: 1.6 s, 0.6 s, 3.1 s the
//! first time and 0.9 s after. TodoMVC's runner takes 13 s: a lowering of 1.2 s for each
//! name the compiler says has no Rust form (it names one at a time).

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

/// The budgets, in a release build: the first questions of a program, and one asked again
/// with a value given.
const FIRST: Duration = Duration::from_millis(5000);
/// The runner's Rust is worked out once for each program, lowering it once for each name
/// tried for a `build.visible` line (the server gives that job four times a job's 15 s).
const RUST: Duration = Duration::from_secs(20);
const EDIT: Duration = Duration::from_millis(1000);

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    use super::*;

    #[test]
    #[ignore = "slow: the full tier"]
    fn the_runner_tabs_questions_are_quick_on_every_example() {
        let app = App::with_worker(Limits { timeout: Duration::from_secs(120), ..Limits::default() }, env!("CARGO_BIN_EXE_graph-web"));
        let scale = if cfg!(debug_assertions) { 10 } else { 1 };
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
            // and the value given again, changed (an edit): what is kept is not worked out again
            let again = first.map(|i| json!([[i["path"], i["start"][0], "ui"], ["__none", 0, "ui"]])).unwrap_or(json!([["__none", 0, "ui"]]));
            let (f3, t_flow3) = req(&app, &mut sid, "POST", "/api/flow", &format!("given={}", enc(&again.to_string())));
            assert!(f3["error"].is_null(), "{}: {f3}", ex.id);
            assert!(f2["error"].is_null(), "{}: {f2}", ex.id);
            let (_, t_tree) = req(&app, &mut sid, "GET", "/api/tree", "");
            let row = format!(
                "{:<11} notebook {:>6} ms  runner {:>6} ms  flow {:>6} ms  flow given {:>6} ms  flow edited {:>6} ms  tree {:>6} ms  ({} inputs, {} structs)",
                ex.id,
                t_nb.as_millis(),
                t_runner.as_millis(),
                t_flow.as_millis(),
                t_flow2.as_millis(),
                t_flow3.as_millis(),
                t_tree.as_millis(),
                f["inputs"].as_array().map_or(0, Vec::len),
                f["structs"].as_array().map_or(0, Vec::len),
            );
            if show {
                eprintln!("{row}");
            }
            let _ = r;
            for (what, t, budget) in [("runner", t_runner, RUST), ("flow", t_flow, FIRST), ("flow given", t_flow2, FIRST), ("flow edited", t_flow3, EDIT), ("tree", t_tree, FIRST)] {
                if t > budget * scale {
                    slow.push(format!("{} {what}: {} ms (budget {} ms)", ex.id, t.as_millis(), (budget * scale).as_millis()));
                }
            }
        }
        assert!(slow.is_empty(), "{slow:?}");
    }
}
