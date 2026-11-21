//! The web REPL's request handling and sessions, without a socket.

use graph_web::{parse_request, App, Limits, Request};
use serde_json::Value;

fn req(
    app: &App,
    sid: &mut Option<String>,
    method: &str,
    path: &str,
    body: &[(&str, &str)],
) -> Value {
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
    });
    if let Some(s) = r.set_session {
        *sid = Some(s);
    }
    assert_eq!(r.status, 200, "{}", r.body);
    serde_json::from_str(&r.body).expect("json")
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

#[test]
fn the_books_repl_session_through_the_web() {
    let app = App::new(Limits::default());
    let mut sid = None;
    assert_eq!(
        req(&app, &mut sid, "POST", "/api/units", &[("on", "1")])["ok"],
        true
    );
    for (line, want) in [
        ("Adult: Int & >= 18;", ""),
        ("Adult", "Int & >= 18"),
        ("age: Adult;", ""),
        ("age + 1", "age + 1, where age: Int & >= 18"),
        ("age: 30;", ""),
        ("age + 1", "31"),
        ("trip:  Kilometres & { amount: 12.5 };", ""),
        ("time:  Hours & { amount: 1 / 4 };", ""),
        ("(trip / time).amount", "50"),
        ("(trip / time).unit.short_name", "\"km/h\""),
    ] {
        let r = req(&app, &mut sid, "POST", "/api/line", &[("line", line)]);
        assert_eq!(r["output"], want, "after `{line}`");
    }
    // the session remembers what was typed
    let s = req(&app, &mut sid, "GET", "/api/session", &[]);
    assert_eq!(s["typed"].as_array().unwrap().len(), 5);
    assert_eq!(s["units"], true);
}

#[test]
fn sessions_are_apart() {
    let app = App::new(Limits::default());
    let (mut a, mut b) = (None, None);
    req(&app, &mut a, "POST", "/api/line", &[("line", "x: 1;")]);
    req(&app, &mut b, "POST", "/api/line", &[("line", "x: 2;")]);
    assert_eq!(
        req(&app, &mut a, "POST", "/api/line", &[("line", "x")])["output"],
        "1"
    );
    assert_eq!(
        req(&app, &mut b, "POST", "/api/line", &[("line", "x")])["output"],
        "2"
    );
    assert_ne!(a, b);
}

#[test]
fn the_runtime_runs_a_struct_and_says_what_changed() {
    let app = App::new(Limits::default());
    let mut sid = None;
    req(
        &app,
        &mut sid,
        "POST",
        "/api/line",
        &[(
            "line",
            "scale: { a: Float64, b: Float64, double: a * 2.0, triple: b * 3.0 };",
        )],
    );
    let r = req(&app, &mut sid, "GET", "/api/runners", &[]);
    let s = &r["runners"][0];
    assert_eq!(s["name"], "scale");
    assert_eq!(s["inputs"][0]["path"], "a");
    assert_eq!(s["inputs"][0]["kind"], "Float64");
    let run = |app: &App, sid: &mut Option<String>, a: &str, b: &str| {
        req(
            app,
            sid,
            "POST",
            "/api/run",
            &[
                ("name", "scale"),
                ("in.a", a),
                ("kind.a", "Float64"),
                ("in.b", b),
                ("kind.b", "Float64"),
                ("out", "double"),
                ("out", "triple"),
            ],
        )
    };
    let r = run(&app, &mut sid, "1", "1");
    assert_eq!(r["outputs"][0]["value"], "2.float");
    let r = run(&app, &mut sid, "4", "1");
    assert_eq!(r["outputs"][0]["value"], "8.float");
    assert_eq!(r["outputs"][0]["changed"], true);
    assert_eq!(r["outputs"][1]["changed"], false);
}

#[test]
fn kept_fields_report_what_next_says() {
    let app = App::new(Limits::default());
    let mut sid = None;
    req(&app, &mut sid, "POST", "/api/line", &[("line", "acc: { step: Int32, total: Int64, grown: total + step, next: { total: Int64 & match grown { t & Int64 => t, _ => 0 } } };")]);
    let r = req(&app, &mut sid, "GET", "/api/runners", &[]);
    let inputs = r["runners"][0]["inputs"].as_array().unwrap().clone();
    assert!(inputs
        .iter()
        .any(|i| i["path"] == "total" && i["kept"] == true));
    let r = req(
        &app,
        &mut sid,
        "POST",
        "/api/run",
        &[
            ("name", "acc"),
            ("in.step", "2"),
            ("kind.step", "Int32"),
            ("in.total", "5"),
            ("kind.total", "Int64"),
            ("out", "grown"),
            ("kept", "total"),
        ],
    );
    assert_eq!(r["outputs"][0]["value"], "7");
    assert_eq!(r["next"][0]["value"], "7");
}

#[test]
fn the_steps_and_the_rust() {
    let app = App::new(Limits::default());
    let mut sid = None;
    req(&app, &mut sid, "POST", "/api/units", &[("on", "1")]);
    let r = req(&app, &mut sid, "GET", "/api/steps?name=pace", &[]);
    let steps = r["steps"].as_array().unwrap();
    let div = steps.iter().find(|s| s["op"] == "div").expect("a division");
    assert!(div["statement"]
        .as_str()
        .unwrap()
        .contains("a.amount / b.amount"));
    assert!(r["left"]
        .as_str()
        .unwrap()
        .contains("distance.amount / taken.amount"));
    let r = req(&app, &mut sid, "GET", "/api/rust", &[]);
    let code = r["rust"].as_str().unwrap();
    assert!(code.contains("pub struct Pace"), "{code}");
    assert!(code.contains("pub struct PaceInputs"), "{code}");
}

#[test]
fn the_page_and_the_limits() {
    let app = App::new(Limits {
        max_program: 100,
        ..Limits::default()
    });
    let mut sid = None;
    let page = app.handle(&Request {
        method: "GET".into(),
        path: "/".into(),
        ..Default::default()
    });
    assert!(page.body.contains("<title>graph REPL</title>"));
    assert!(page.set_session.is_some());
    let r = req(
        &app,
        &mut sid,
        "POST",
        "/api/line",
        &[("line", &format!("x: {};", "1 + ".repeat(40) + "1"))],
    );
    assert!(r["error"].as_str().unwrap().contains("over 100 bytes"));
    // a request read from bytes
    let raw = b"POST /api/line HTTP/1.1\r\nHost: x\r\nCookie: a=b; sid=abc\r\nContent-Length: 9\r\n\r\nline=x%3";
    assert!(parse_request(raw).is_none(), "not whole yet");
    let raw = b"POST /api/line HTTP/1.1\r\nHost: x\r\nCookie: a=b; sid=abc\r\nContent-Length: 9\r\n\r\nline=x%3B";
    let r = parse_request(raw).unwrap();
    assert_eq!(
        (r.path.as_str(), r.session.as_deref(), r.body.as_str()),
        ("/api/line", Some("abc"), "line=x%3B")
    );
    assert_eq!(
        graph_web::form(&r.body),
        vec![("line".to_string(), "x;".to_string())]
    );
}

#[test]
fn a_struct_with_too_many_sessions_forgets_the_oldest() {
    let app = App::new(Limits {
        max_sessions: 2,
        ..Limits::default()
    });
    let (mut a, mut b, mut c) = (None, None, None);
    req(&app, &mut a, "POST", "/api/line", &[("line", "x: 1;")]);
    req(&app, &mut b, "POST", "/api/line", &[("line", "x: 2;")]);
    req(&app, &mut c, "POST", "/api/line", &[("line", "x: 3;")]);
    // `a` was forgotten: its next request starts afresh
    let r = req(&app, &mut a, "POST", "/api/line", &[("line", "x")]);
    assert!(r["output"].as_str().unwrap().starts_with("error"), "{r}");
}
