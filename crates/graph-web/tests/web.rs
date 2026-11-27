//! The web REPL's request handling and sessions, without a socket.

use graph_web::{parse_request, App, Limits, Request};
use serde_json::Value;
use std::time::Duration;

/// The app, each compile in a child process of the real server program.
fn app(limits: Limits) -> App {
    App::with_worker(limits, env!("CARGO_BIN_EXE_graph-web"))
}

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
        client: None,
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
    let app = app(Limits::default());
    let mut sid = None;
    let r = req(&app, &mut sid, "POST", "/api/units", &[("on", "1")]);
    assert_eq!(r["ok"], true, "{r}");
    for (line, want) in [
        ("Adult: Int: >= 18;", ""),
        ("Adult", "Int: >= 18"),
        ("age: Adult;", ""),
        ("age + 1", "age + 1, where age: Int: >= 18"),
        ("age: 30;", ""),
        ("age + 1", "31"),
        ("trip:  Kilometres: { amount: 12.5 };", ""),
        ("time:  Hours: { amount: 1 / 4 };", ""),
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
    let app = app(Limits::default());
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
    let app = app(Limits::default());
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
    let app = app(Limits::default());
    let mut sid = None;
    req(&app, &mut sid, "POST", "/api/line", &[("line", "acc: { step: Int32, total: Int64, grown: total + step, next: { total: Int64: match grown { t: Int64 => t, _ => 0 } } };")]);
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
    let app = app(Limits::default());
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
    let app = app(Limits {
        max_program: 100,
        ..Limits::default()
    });
    let mut sid = None;
    let page = app.handle(&Request {
        method: "GET".into(),
        path: "/".into(),
        ..Default::default()
    });
    assert!(page.body.contains("<title>graph notebook</title>"));
    // the page before the notebook is gone
    let classic = app.handle(&Request {
        method: "GET".into(),
        path: "/classic".into(),
        ..Default::default()
    });
    assert_eq!(classic.status, 404);
    // looking makes no session: one is made when something is sent
    assert!(page.set_session.is_none());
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
fn a_client_with_too_many_sessions_forgets_its_oldest() {
    let app = app(Limits {
        max_sessions_per_client: 2,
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

fn line(app: &App, sid: &mut Option<String>, l: &str) -> String {
    req(app, sid, "POST", "/api/line", &[("line", l)])["output"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn include_reads_only_the_bundled_files() {
    let app = app(Limits::default());
    let mut sid = None;
    // no file of the host: only the examples' files, part of the program
    for f in [
        "/etc/passwd",
        "/dev/zero",
        "Cargo.toml",
        "../graph/examples/units/units.graph",
    ] {
        let out = line(&app, &mut sid, &format!("include \"{f}\";"));
        assert!(
            out.contains("it is not among the files given"),
            "{f}: {out}"
        );
        assert!(!out.contains("root"), "{out}");
    }
    let out = line(&app, &mut sid, "include \"x.graph\" as geo;");
    assert!(out.contains("it is not among the files given"), "{out}");
    // a bundled file is read as `graph!` reads it: a scope of its own whose names are seen
    let out = line(
        &app,
        &mut sid,
        "include \"crates/graph/examples/units/units.graph\";",
    );
    assert_eq!(out, "", "{out}");
    assert_eq!(line(&app, &mut sid, "metre.short_name"), "\"m\"");
    req(&app, &mut sid, "POST", "/api/units", &[("on", "0")]);
    assert_eq!(line(&app, &mut sid, "1 + 1"), "2");
}

#[test]
fn a_compile_that_aborts_kills_only_its_process() {
    let app = app(Limits::default());
    let mut sid = None;
    // more memory than the limit: the child dies, the server answers
    for _ in 0..6 {
        let out = line(
            &app,
            &mut sid,
            "(format: { text: \"{:3000000000}\", with: [1] }).value",
        );
        assert!(out.starts_with("error"), "{out}");
    }
    // the slots are free again, in this session and another
    assert_eq!(line(&app, &mut sid, "1 + 1"), "2");
    let mut other = None;
    assert_eq!(line(&app, &mut other, "2 + 2"), "4");
}

/// A stand-in worker: a shell script doing `body` (always the same, whatever the program).
fn fake_worker(name: &str, body: &str) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let d = std::env::temp_dir().join(format!("graph-web-test-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join(name);
    std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

#[test]
fn a_compile_that_never_ends_is_killed_and_frees_its_slot() {
    let limits = Limits {
        timeout: Duration::from_millis(500),
        max_running: 2,
        ..Limits::default()
    };
    // a worker that never answers: each compile is killed at the time limit, and its slot
    // given back (with two slots, a third compile would be "busy" if one were kept)
    let app = App::with_worker(limits, fake_worker("hang.sh", "exec sleep 600"));
    let mut sid = None;
    for _ in 0..4 {
        let out = line(&app, &mut sid, "1 + 1");
        assert!(out.contains("given up"), "{out}");
    }
    // a worker that dies (as on an abort or a stack overflow)
    let app = App::with_worker(limits, fake_worker("crash.sh", "kill -SEGV $$"));
    for _ in 0..4 {
        let out = line(&app, &mut sid, "1 + 1");
        assert!(out.contains("the compile stopped"), "{out}");
    }
}

#[test]
fn malformed_requests_do_not_panic() {
    assert!(
        parse_request("POST / HTTP/1.1\r\nContent-Length: 1\r\n\r\n\u{e9}".as_bytes()).is_some()
    );
    assert!(parse_request(b"POST / HTTP/1.1\r\nContent-Length: x\r\n\r\n").is_none());
    assert!(parse_request(b"\r\n\r\n").is_none());
    assert!(parse_request(b"GET\r\n\r\n").is_none());
    assert!(parse_request(&[0xff, 0xfe, b' ', 0x80, b'\r', b'\n', b'\r', b'\n']).is_some());
    assert_eq!(
        graph_web::form("a=%a\u{e9}"),
        vec![("a".into(), "%a\u{e9}".into())]
    );
    assert_eq!(graph_web::form("a=%"), vec![("a".into(), "%".into())]);
    assert_eq!(
        graph_web::form("a=%zz&b=%C3%A9"),
        vec![("a".into(), "%zz".into()), ("b".into(), "\u{e9}".into())]
    );
}

#[test]
fn requests_without_a_session_take_none_from_others() {
    let app = app(Limits {
        max_sessions: 2,
        max_sessions_per_client: 2,
        ..Limits::default()
    });
    let (mut a, mut b) = (None, None);
    line(&app, &mut a, "x: 1;");
    line(&app, &mut b, "x: 2;");
    // looking, with no cookie, makes no session
    for _ in 0..5 {
        let mut none = None;
        req(&app, &mut none, "GET", "/api/session", &[]);
        assert!(none.is_none());
    }
    // a new client, with all sessions in use and none idle: refused, nobody forgotten
    let r = app.handle(&Request {
        method: "POST".into(),
        path: "/api/line".into(),
        body: "line=x%3A+3%3B".into(),
        client: Some("10.0.0.9".parse().unwrap()),
        ..Default::default()
    });
    assert!(r.body.contains("too many sessions"), "{}", r.body);
    assert_eq!(line(&app, &mut a, "x"), "1");
    assert_eq!(line(&app, &mut b, "x"), "2");
}

#[test]
fn requests_of_one_session_are_answered_one_at_a_time() {
    let app = std::sync::Arc::new(app(Limits::default()));
    let mut sid = None;
    line(&app, &mut sid, "a0: 0;");
    let hs: Vec<_> = (1..=4)
        .map(|i| {
            let (app, sid) = (app.clone(), sid.clone());
            std::thread::spawn(move || {
                let mut sid = sid;
                line(&app, &mut sid, &format!("a{i}: {i};"));
            })
        })
        .collect();
    for h in hs {
        h.join().unwrap();
    }
    // every statement was kept: none was lost to another request's answer
    for i in 0..=4 {
        assert_eq!(line(&app, &mut sid, &format!("a{i}")), i.to_string());
    }
}

#[test]
fn the_memory_limit_holds_in_the_child() {
    // too little memory for any compile: the child fails, the server answers
    let small = app(Limits {
        memory: 32 << 20,
        ..Limits::default()
    });
    let mut sid = None;
    let out = line(&small, &mut sid, "1 + 1");
    assert!(out.starts_with("error"), "{out}");
    let ok = app(Limits::default());
    assert_eq!(line(&ok, &mut sid, "1 + 1"), "2");
}

#[test]
fn defs_and_the_library_panel() {
    let app = app(Limits::default());
    let mut sid = None;
    // with nothing typed, there is nothing defined (and asking makes no session)
    let r = req(&app, &mut sid, "GET", "/api/defs", &[]);
    assert_eq!(r["defs"].as_array().unwrap().len(), 0, "{r}");
    assert!(sid.is_none());
    req(&app, &mut sid, "POST", "/api/units", &[("on", "1")]);
    assert_eq!(line(&app, &mut sid, "age: 30;"), "");
    assert_eq!(
        line(&app, &mut sid, "scale: { a: Float64, double: a * 2.0 };"),
        ""
    );
    let r = req(&app, &mut sid, "GET", "/api/defs", &[]);
    let defs = r["defs"].as_array().unwrap();
    assert_eq!(defs[0]["name"], "age");
    assert_eq!(defs[0]["answer"], "30");
    assert_eq!(defs[0]["group"], "typed");
    assert_eq!(defs[1]["name"], "scale");
    assert_eq!(defs[1]["runs"], true);
    assert!(defs
        .iter()
        .any(|d| d["name"] == "Kilometres" && d["group"] == "units.graph"));
    // a prefix, and the library
    let r = req(&app, &mut sid, "GET", "/api/defs?of=sc", &[]);
    assert_eq!(r["defs"].as_array().unwrap().len(), 1, "{r}");
    let r = req(&app, &mut sid, "GET", "/api/defs?of=library%20jo", &[]);
    assert_eq!(r["defs"][0]["name"], "join", "{r}");
    // the same through the REPL's line
    let out = line(&app, &mut sid, ":defs a");
    assert_eq!(out, "typed:\n  age: 30");
    assert!(line(&app, &mut sid, ":defs").contains("\nunits.graph:\n"));
    assert!(line(&app, &mut sid, ":help").contains(":defs"));
    // the page shows the library's docs in its Docs pane (`/api/docs`); `:defs` stays
    let page = app.handle(&Request {
        method: "GET".into(),
        path: "/".into(),
        ..Default::default()
    });
    assert!(page.body.contains("id=\"t-docs\""));
    assert!(page.body.contains("/api/docs"));
}

#[test]
fn completion_through_the_web() {
    let app = app(Limits::default());
    let mut sid = None;
    // asking makes no session
    let r = req(&app, &mut sid, "GET", "/api/complete?line=spl&pos=3", &[]);
    assert!(sid.is_none());
    assert_eq!(r["start"], 0);
    assert!(r["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c == "split"));
    // a statement typed without its `;`
    assert_eq!(line(&app, &mut sid, "a: [1, 2, 3]"), "");
    let r = req(&app, &mut sid, "GET", "/api/complete?line=a.so&pos=4", &[]);
    assert_eq!(r["start"], 2);
    assert_eq!(r["candidates"], serde_json::json!(["sorted"]));
    // positions are counted in characters
    let r = req(
        &app,
        &mut sid,
        "GET",
        "/api/complete?line=%22%C3%A9%22%3B%20a.su&pos=9",
        &[],
    );
    assert_eq!(r["start"], 7, "{r}");
    assert_eq!(r["candidates"], serde_json::json!(["sum"]));
    // the page completes with Tab in a cell (when suggestions are shown; else Tab indents)
    // and shows suggestions
    let page = app.handle(&Request {
        method: "GET".into(),
        path: "/".into(),
        ..Default::default()
    });
    assert!(page.body.contains("{ key:\"Tab\", run:() => { if (!$(\"chips\")?.children.length"));
    assert!(page.body.contains("id=\"chips\""));
}
