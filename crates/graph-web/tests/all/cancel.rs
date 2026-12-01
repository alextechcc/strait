//! A newer edit or request for the same notebook cancels the one still running (DESIGN_TYPES
//! §8, decided F; `graph-web/src/cancel.rs`): the request cancelled is answered "content
//! modified" (409, `cancelled`), its job stopped at the compiler's next step, and the newer
//! one is answered without waiting for the older to end.

use graph_web::{App, Limits, Request, Response};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn app(limits: Limits) -> App {
    App::with_worker(limits, env!("CARGO_BIN_EXE_graph-web"))
}

fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn call(app: &App, sid: &Option<String>, method: &str, path: &str, body: &[(&str, &str)]) -> Response {
    let (path, query) = match path.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (path.to_string(), String::new()),
    };
    let body = body.iter().map(|(k, v)| format!("{}={}", enc(k), enc(v))).collect::<Vec<_>>().join("&");
    app.handle(&Request { method: method.into(), path, query, body, session: sid.clone(), client: None })
}

fn cells_json(cells: &[(&str, &str)]) -> String {
    Value::Array(cells.iter().map(|(id, code)| json!({ "id": id, "code": code })).collect()).to_string()
}

/// A run of the notebook: its answer's status and body.
fn run(app: &App, sid: &Option<String>, cells: &[(&str, &str)]) -> (u16, Value) {
    let r = call(app, sid, "POST", "/api/notebook", &[("cells", &cells_json(cells))]);
    (r.status, serde_json::from_str(&r.body).expect("json"))
}

/// A session, with a quick run.
fn session(app: &App) -> Option<String> {
    let r = call(app, &None, "POST", "/api/notebook", &[("cells", &cells_json(&[("a", "x: 1;\nx")]))]);
    assert_eq!(r.status, 200, "{}", r.body);
    r.set_session
}

fn out(r: &Value, id: &str) -> String {
    let results = r["results"].as_array().unwrap_or_else(|| panic!("no results: {r}"));
    results.iter().find(|x| x["id"] == id).map(|x| x["output"].as_str().unwrap_or_else(|| panic!("{x}")).to_string()).unwrap_or_default()
}

/// A cell that takes a few seconds to work out (`n` = 50,000: about 3 s), in little memory
/// (the worker's is capped).
fn slow(n: u32) -> String {
    format!("n: [[y * x for y in 1..30].sum % 7 for x in 1..{n}].sum;\nn")
}

fn cancelled(status: u16, v: &Value) -> bool {
    status == 409 && v["cancelled"] == true && v["error"].as_str().is_some_and(|e| e.starts_with("content modified"))
}

#[test]
fn a_newer_run_cancels_the_one_still_running() {
    let app = Arc::new(app(Limits::default()));
    let sid = session(&app);
    let slow_cell = slow(50_000);
    // the slow cell, whole: how long it takes
    let t = Instant::now();
    let (st, whole) = run(&app, &sid, &[("a", &slow_cell)]);
    let slow_took = t.elapsed();
    assert_eq!(st, 200, "{whole}");
    assert!(!out(&whole, "a").is_empty(), "{whole}");
    // it again, and a quick run asked while it runs
    let first = {
        let (app, sid, cell) = (app.clone(), sid.clone(), slow_cell.clone());
        std::thread::spawn(move || run(&app, &sid, &[("a", &cell)]))
    };
    std::thread::sleep(slow_took / 4);
    let t = Instant::now();
    let (st, quick) = run(&app, &sid, &[("a", "y: 2;\ny + 1")]);
    let quick_took = t.elapsed();
    let (first_st, first) = first.join().unwrap();
    assert!(cancelled(first_st, &first), "the slow run is answered content modified: {first_st} {first}");
    assert_eq!(st, 200, "{quick}");
    assert_eq!(out(&quick, "a"), "3", "{quick}");
    // (the slow one was stopped, not waited for)
    assert!(quick_took < slow_took / 2, "the quick run took {quick_took:?}, the slow one whole {slow_took:?}");
    // the session holds the newer run, never the older
    let r = call(&app, &sid, "GET", "/api/notebook", &[]);
    let nb: Value = serde_json::from_str(&r.body).unwrap();
    assert_eq!(nb["cells"][0]["code"], "y: 2;\ny + 1", "{nb}");
}

/// Three quick requests: the first slow and running, the second waiting for it, the third the
/// newest. The first is stopped and the second never runs: both are answered content modified,
/// and the third is answered as it would be alone.
#[test]
fn only_the_newest_of_three_quick_runs_is_worked_out() {
    let app = Arc::new(app(Limits::default()));
    let sid = session(&app);
    let slow_cell = slow(50_000);
    let t = Instant::now();
    let (st, whole) = run(&app, &sid, &[("a", &slow_cell)]);
    let slow_took = t.elapsed();
    assert_eq!(st, 200);
    assert!(!out(&whole, "a").is_empty(), "{whole}");
    let spawn = |cells: Vec<(String, String)>| {
        let (app, sid) = (app.clone(), sid.clone());
        std::thread::spawn(move || {
            let cells: Vec<(&str, &str)> = cells.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
            let t = Instant::now();
            let r = run(&app, &sid, &cells);
            (r, t.elapsed())
        })
    };
    let first = spawn(vec![("a".into(), slow_cell.clone())]);
    std::thread::sleep(slow_took / 5);
    let second = spawn(vec![("a".into(), slow_cell.clone()), ("b".into(), "z: 5;".into())]);
    std::thread::sleep(Duration::from_millis(50));
    let third = spawn(vec![("a".into(), "w: 7;\nw * 6".into())]);
    let ((s1, r1), _) = first.join().unwrap();
    let ((s2, r2), took2) = second.join().unwrap();
    let ((s3, r3), took3) = third.join().unwrap();
    assert!(cancelled(s1, &r1), "{s1} {r1}");
    assert!(cancelled(s2, &r2), "{s2} {r2}");
    assert_eq!(s3, 200, "{r3}");
    assert_eq!(out(&r3, "a"), "42", "{r3}");
    assert!(took2 < slow_took / 2 && took3 < slow_took / 2, "{took2:?} {took3:?}, the slow run whole {slow_took:?}");
}

/// A tree of the values (`/api/tree`) cancelled while its program is compiled leaves the
/// warm worker's programs right: the same tree asked again, and again from what it kept, is
/// the tree a session never cancelled gets.
#[test]
fn a_cancelled_compile_is_not_kept() {
    let cell = slow(25_000).replace("\nn", "\nm: n % 7;\nn");
    let tree = |app: &App, sid: &Option<String>| -> (u16, Value) {
        let r = call(app, sid, "GET", "/api/tree?given=%5B%5D&asks=%5B%5D&loaded_key=", &[]);
        let mut v: Value = serde_json::from_str(&r.body).expect("json");
        // (a set's names, in the order a worker's hash gives them)
        if let Some(c) = v["computed"].as_array_mut() {
            c.sort_by_key(|x| x.to_string());
        }
        (r.status, v)
    };
    // a session never cancelled
    let plain = app(Limits::default());
    let psid = session(&plain);
    let (st, r) = run(&plain, &psid, &[("a", &cell)]);
    assert_eq!(st, 200);
    let n = out(&r, "a");
    assert!(!n.is_empty(), "{r}");
    let t = Instant::now();
    let (st, want) = tree(&plain, &psid);
    let took = t.elapsed();
    assert_eq!(st, 200, "{want}");
    assert!(want.to_string().contains(&n), "the tree holds n = {n}: {want}");
    // the same tree, cancelled by the same asked again
    let app = Arc::new(app(Limits::default()));
    let sid = session(&app);
    assert_eq!(run(&app, &sid, &[("a", &cell)]).0, 200);
    let first = {
        let (app, sid) = (app.clone(), sid.clone());
        std::thread::spawn(move || tree(&app, &sid))
    };
    std::thread::sleep(took / 4);
    let (st, again) = tree(&app, &sid);
    let (s1, r1) = first.join().unwrap();
    assert!(cancelled(s1, &r1), "{s1} {r1}");
    assert_eq!(st, 200, "{again}");
    assert_eq!(again, want);
    // and from the program the worker kept
    let (st, kept) = tree(&app, &sid);
    assert_eq!(st, 200);
    assert_eq!(kept, want);
}

/// Off (`Limits::cancel`), each request is worked out in turn, as before.
#[test]
fn with_cancelling_off_each_run_is_answered() {
    let app = Arc::new(app(Limits { cancel: false, ..Limits::default() }));
    let sid = session(&app);
    let first = {
        let (app, sid) = (app.clone(), sid.clone());
        std::thread::spawn(move || run(&app, &sid, &[("a", &slow(15_000))]))
    };
    std::thread::sleep(Duration::from_millis(100));
    let (st, r) = run(&app, &sid, &[("a", "y: 2;\ny + 1")]);
    let (s1, r1) = first.join().unwrap();
    assert_eq!((s1, st), (200, 200), "{r1} {r}");
    assert!(!out(&r1, "a").is_empty());
    assert_eq!(out(&r, "a"), "3");
}

mod slow {
    use super::*;

    /// Typing in a cell of a mid-size notebook, a run asked at each keystroke (as an editor
    /// that runs on every change asks): how long after the last keystroke its answer comes,
    /// with cancelling off (each run worked out in turn) and on. Written to standard error
    /// (IMPLEMENTATION_LOG, "cancel-round").
    #[test]
    #[ignore = "slow: the full tier (a measurement)"]
    fn typing_in_a_notebook_answers_the_last_keystroke_sooner() {
        let example = std::env::var("CANCEL_EXAMPLE").unwrap_or_else(|_| "todomvc".into());
        let gap: u64 = std::env::var("CANCEL_GAP_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(120);
        let cells: Vec<Value> = {
            let a = App::with_worker(Limits::default(), env!("CARGO_BIN_EXE_graph-web"));
            let r = a.handle(&Request { method: "GET".into(), path: "/api/example".into(), query: format!("id={example}"), body: String::new(), session: None, client: None });
            let v: Value = serde_json::from_str(&r.body).unwrap();
            v["notebook"].as_array().cloned().unwrap_or_default()
        };
        assert!(!cells.is_empty(), "no example {example}");
        let typed = "total: [1, 2, 3].sum * 10;";
        let notebook = |k: usize| -> String {
            let mut cs: Vec<Value> = cells.iter().enumerate().map(|(i, c)| {
                let mut c = c.clone();
                c["id"] = json!(format!("c{i}"));
                c
            }).collect();
            cs.push(json!({ "id": "typed", "code": format!("{}\ntotal", &typed[..k]) }));
            Value::Array(cs).to_string()
        };
        for cancel in [false, true] {
            let app = Arc::new(app(Limits { cancel, timeout: Duration::from_secs(120), ..Limits::default() }));
            let sid = session(&app);
            // the notebook run once whole first (the worker warm), and how long that takes
            let t = Instant::now();
            let r = call(&app, &sid, "POST", "/api/notebook", &[("cells", &notebook(typed.len()))]);
            let whole = t.elapsed();
            assert_eq!(r.status, 200, "{}", r.body);
            let mut runs = Vec::new();
            let start = Instant::now();
            for k in 1..=typed.len() {
                let (app, sid, cells) = (app.clone(), sid.clone(), notebook(k));
                runs.push(std::thread::spawn(move || {
                    let r = call(&app, &sid, "POST", "/api/notebook", &[("cells", &cells)]);
                    (r.status, Instant::now())
                }));
                if k < typed.len() {
                    std::thread::sleep(Duration::from_millis(gap));
                }
            }
            let last_key = start.elapsed();
            let answers: Vec<(u16, Instant)> = runs.into_iter().map(|h| h.join().unwrap()).collect();
            let (last_status, last_at) = *answers.last().unwrap();
            assert_eq!(last_status, 200);
            let after_last = last_at.duration_since(start).saturating_sub(last_key);
            let worked = answers.iter().filter(|(s, _)| *s == 200).count();
            let idle = answers.iter().map(|(_, at)| at.duration_since(start)).max().unwrap().saturating_sub(last_key);
            eprintln!(
                "cancel-round: {example}, {} keystrokes {gap} ms apart, a run whole {:.0} ms: cancelling {}: the newest answer {:.0} ms after the last keystroke, every answer {:.0} ms after; {worked} runs worked out, {} content modified",
                typed.len(),
                whole.as_secs_f64() * 1000.0,
                if cancel { "on" } else { "off" },
                after_last.as_secs_f64() * 1000.0,
                idle.as_secs_f64() * 1000.0,
                answers.len() - worked,
            );
        }
        // the page before: one run on its way at a time, and when it comes back the newest
        // text asked if it changed meanwhile (its `runAgain`; its 350 ms wait after an edit left
        // out, as above)
        let app = Arc::new(app(Limits { timeout: Duration::from_secs(120), ..Limits::default() }));
        let sid = session(&app);
        assert_eq!(call(&app, &sid, "POST", "/api/notebook", &[("cells", &notebook(typed.len()))]).status, 200);
        let (keys, typedk) = std::sync::mpsc::channel::<usize>();
        let page = {
            let (app, sid, cells) = (app.clone(), sid.clone(), (0..=typed.len()).map(&notebook).collect::<Vec<_>>());
            std::thread::spawn(move || {
                let mut runs = 0;
                while let Ok(mut k) = typedk.recv() {
                    while let Ok(newer) = typedk.try_recv() {
                        k = newer;
                    }
                    assert_eq!(call(&app, &sid, "POST", "/api/notebook", &[("cells", &cells[k])]).status, 200);
                    runs += 1;
                    if k == cells.len() - 1 {
                        return (Instant::now(), runs);
                    }
                }
                unreachable!()
            })
        };
        let start = Instant::now();
        for k in 1..=typed.len() {
            keys.send(k).unwrap();
            if k < typed.len() {
                std::thread::sleep(Duration::from_millis(gap));
            }
        }
        let last_key = start.elapsed();
        let (at, runs) = page.join().unwrap();
        eprintln!(
            "cancel-round: {example}, {} keystrokes {gap} ms apart: the page before (one run on its way): the newest answer {:.0} ms after the last keystroke; {runs} runs worked out",
            typed.len(),
            at.duration_since(start).saturating_sub(last_key).as_secs_f64() * 1000.0,
        );
    }
}
