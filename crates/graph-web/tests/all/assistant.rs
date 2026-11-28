//! The notebook assistant against a mock OpenAI-style server: streaming, tool calls and
//! proposals (checked in the real sandboxed worker), malformed arguments, a server still
//! loading, timeouts, the step limit, the key; and a turn as a job of the server: it runs
//! with no one listening, a stream broken mid-answer is read again with nothing missed or
//! twice, a reload finds the turn, Stop ends it, finished turns are forgotten after a
//! while, and the queue, the turns kept and the streams are bounded.

use graph_web::assistant::{Assistant, Config, Conn};
use graph_web::{App, Limits, Request};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const KEY: &str = "test-key-0123456789";

/// What the mock does with one chat request.
#[derive(Clone)]
enum Reply {
    /// Streams these `data:` payloads (a pause before each).
    Sse(Vec<String>, Duration),
    /// Answers this status and body.
    Status(u16, String),
    /// Says nothing for this long.
    Hang(Duration),
}

struct Mock {
    port: u16,
    replies: Arc<Mutex<VecDeque<Reply>>>,
    /// Each chat request's body and Authorization header.
    seen: Arc<Mutex<Vec<(Value, String)>>>,
    /// Set when a client went away while a stream was being written.
    client_left: Arc<AtomicBool>,
}

fn read_request(s: &mut TcpStream) -> Option<(String, String, String)> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        if let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&buf[..end]).to_string();
            let len: usize = head
                .lines()
                .find_map(|l| {
                    l.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .map(|v| v.trim().parse().unwrap_or(0))
                })
                .unwrap_or(0);
            while buf.len() < end + 4 + len {
                let n = s.read(&mut chunk).ok()?;
                if n == 0 {
                    return None;
                }
                buf.extend_from_slice(&chunk[..n]);
            }
            let path = head.split(' ').nth(1).unwrap_or("").to_string();
            let auth = head
                .lines()
                .find_map(|l| l.strip_prefix("Authorization: ").map(String::from))
                .unwrap_or_default();
            let body = String::from_utf8_lossy(&buf[end + 4..end + 4 + len]).to_string();
            return Some((path, auth, body));
        }
        let n = s.read(&mut chunk).ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
    }
}

fn mock(replies: Vec<Reply>) -> Mock {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let replies = Arc::new(Mutex::new(VecDeque::from(replies)));
    let seen = Arc::new(Mutex::new(Vec::new()));
    let client_left = Arc::new(AtomicBool::new(false));
    let (r, sn, cl) = (replies.clone(), seen.clone(), client_left.clone());
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            let (r, sn, cl) = (r.clone(), sn.clone(), cl.clone());
            std::thread::spawn(move || {
                let Some((path, auth, body)) = read_request(&mut s) else {
                    return;
                };
                if path == "/health" {
                    let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 15\r\n\r\n{\"status\":\"ok\"}");
                    return;
                }
                if path == "/props" {
                    let b = "{\"is_sleeping\":false}";
                    let _ = s.write_all(
                        format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{b}", b.len())
                            .as_bytes(),
                    );
                    return;
                }
                sn.lock()
                    .unwrap()
                    .push((serde_json::from_str(&body).unwrap_or(Value::Null), auth));
                let reply = r.lock().unwrap().pop_front().unwrap_or(Reply::Status(
                    500,
                    "{\"error\":{\"message\":\"no more replies\"}}".into(),
                ));
                match reply {
                    Reply::Status(code, b) => {
                        let _ = s.write_all(format!("HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{b}", b.len()).as_bytes());
                    }
                    Reply::Hang(d) => std::thread::sleep(d),
                    Reply::Sse(events, pause) => {
                        let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n");
                        for e in events
                            .iter()
                            .map(|e| format!("data: {e}\n\n"))
                            .chain(std::iter::once("data: [DONE]\n\n".to_string()))
                        {
                            std::thread::sleep(pause);
                            let chunk = format!("{:x}\r\n{e}\r\n", e.len());
                            if s.write_all(chunk.as_bytes())
                                .and_then(|_| s.flush())
                                .is_err()
                            {
                                cl.store(true, Ordering::SeqCst);
                                return;
                            }
                        }
                        let _ = s.write_all(b"0\r\n\r\n");
                    }
                }
            });
        }
    });
    Mock {
        port,
        replies,
        seen,
        client_left,
    }
}

fn delta(d: Value) -> String {
    json!({ "choices": [{ "index": 0, "delta": d, "finish_reason": null }] }).to_string()
}
fn finish(reason: &str) -> String {
    json!({ "choices": [{ "index": 0, "delta": {}, "finish_reason": reason }], "usage": { "prompt_tokens": 3000 } }).to_string()
}
/// An answer: thinking, then text.
fn answer(thinking: &str, text: &str) -> Reply {
    let mut ev = vec![delta(json!({ "reasoning_content": thinking }))];
    for w in text.split_inclusive(' ') {
        ev.push(delta(json!({ "content": w })));
    }
    ev.push(finish("stop"));
    Reply::Sse(ev, Duration::from_millis(1))
}
/// A call, its arguments streamed in pieces.
fn call(name: &str, args: &str) -> Reply {
    let mut ev = vec![delta(json!({ "reasoning_content": "I will call a tool." }))];
    ev.push(delta(json!({ "tool_calls": [{ "index": 0, "id": format!("call_{name}"), "type": "function", "function": { "name": name, "arguments": "" } }] })));
    let cs: Vec<char> = args.chars().collect();
    for piece in cs.chunks(7) {
        ev.push(delta(json!({ "tool_calls": [{ "index": 0, "function": { "arguments": piece.iter().collect::<String>() } }] })));
    }
    ev.push(finish("tool_calls"));
    Reply::Sse(ev, Duration::from_millis(1))
}

struct Setup {
    app: Arc<App>,
    asst: Arc<Assistant>,
    mock: Mock,
    _dir: std::path::PathBuf,
}

fn setup(replies: Vec<Reply>, tune: impl FnOnce(&mut Config)) -> Setup {
    let mock = mock(replies);
    let dir = std::env::temp_dir().join(format!(
        "graph-web-asst-{}-{}",
        std::process::id(),
        mock.port
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let key_file = dir.join("key");
    std::fs::write(&key_file, format!("{KEY}\n")).unwrap();
    let mut cfg = Config {
        url: format!("http://127.0.0.1:{}", mock.port),
        key_file: Some(key_file),
        ..Config::default()
    };
    cfg.timeouts.first_token = Duration::from_secs(20);
    cfg.timeouts.idle = Duration::from_secs(10);
    cfg.wake_for = Duration::from_secs(30);
    tune(&mut cfg);
    let app = Arc::new(App::with_worker(
        Limits::default(),
        env!("CARGO_BIN_EXE_graph-web"),
    ));
    Setup {
        app,
        asst: Arc::new(Assistant::new(cfg)),
        mock,
        _dir: dir,
    }
}

fn chat_req(session: &str, cells: Value, message: &str) -> Request {
    Request {
        method: "POST".into(),
        path: "/api/assistant/chat".into(),
        body: json!({ "conversation": [], "cells": cells, "message": message }).to_string(),
        session: Some(session.into()),
        ..Request::default()
    }
}

fn get_req(session: &str, path: &str, query: &str) -> Request {
    Request {
        method: "GET".into(),
        path: path.into(),
        query: query.into(),
        session: Some(session.into()),
        ..Request::default()
    }
}

/// A plain answer's status and JSON.
fn answer_of(s: &Setup, req: &Request) -> (u16, Value) {
    let mut out = Vec::new();
    s.asst.handle(&s.app, req, &mut out);
    let text = String::from_utf8_lossy(&out).to_string();
    assert!(!text.contains(KEY), "the key must never reach the browser");
    let (head, body) = text.split_once("\r\n\r\n").expect("an HTTP answer");
    let code = head.split(' ').nth(1).unwrap().parse().unwrap();
    (code, serde_json::from_str(body).unwrap_or(Value::Null))
}

/// Starts a turn: its number, or the status and the error.
fn start(s: &Setup, req: &Request) -> Result<u64, (u16, String)> {
    let (code, v) = answer_of(s, req);
    match v["turn"].as_u64() {
        Some(t) if code == 200 => Ok(t),
        _ => Err((code, v["error"].as_str().unwrap_or("").to_string())),
    }
}

/// The numbered events of a stream: only the whole ones (a stream cut short may end in
/// the middle of one).
fn numbered(bytes: &[u8]) -> Vec<(u64, String, Value)> {
    let text = String::from_utf8_lossy(bytes);
    let Some((head, body)) = text.split_once("\r\n\r\n") else {
        return Vec::new();
    };
    assert!(head.contains("text/event-stream"), "{head}");
    let whole = &body[..body.rfind("\n\n").map_or(0, |k| k + 2)];
    whole
        .split("\n\n")
        .filter_map(|b| {
            let id = b.lines().find_map(|l| l.strip_prefix("id: "))?;
            let ev = b.lines().find_map(|l| l.strip_prefix("event: "))?;
            let data = b.lines().find_map(|l| l.strip_prefix("data: "))?;
            Some((
                id.parse().unwrap(),
                ev.to_string(),
                serde_json::from_str(data).unwrap(),
            ))
        })
        .collect()
}

/// Reads a turn's events after `after` on `out`.
fn listen_on(s: &Setup, session: &str, turn: u64, after: u64, out: &mut dyn Conn) {
    s.asst.handle(
        &s.app,
        &get_req(
            session,
            "/api/assistant/events",
            &format!("turn={turn}&after={after}"),
        ),
        out,
    );
}

/// Every event of a turn after `after`, to its end.
fn listen(s: &Setup, session: &str, turn: u64, after: u64) -> Vec<(u64, String, Value)> {
    let mut out = Vec::new();
    listen_on(s, session, turn, after, &mut out);
    assert!(!String::from_utf8_lossy(&out).contains(KEY));
    numbered(&out)
}

/// A whole turn: started, then read to its end. A turn refused at the start gives its
/// error as the one event.
fn run(s: &Setup, req: &Request) -> Vec<(String, Value)> {
    let session = req.session.clone().unwrap_or_default();
    match start(s, req) {
        Ok(t) => listen(s, &session, t, 0)
            .into_iter()
            .map(|(_, k, v)| (k, v))
            .collect(),
        Err((_, e)) => vec![("error".into(), json!({ "message": e }))],
    }
}

/// The events of an old-style answer (kept for the real-model test's printing).
fn events(bytes: &[u8]) -> Vec<(String, Value)> {
    numbered(bytes).into_iter().map(|(_, k, v)| (k, v)).collect()
}

fn of<'a>(evs: &'a [(String, Value)], kind: &str) -> Vec<&'a Value> {
    evs.iter()
        .filter(|(k, _)| k == kind)
        .map(|(_, v)| v)
        .collect()
}

fn cells() -> Value {
    json!([{ "id": "c1", "code": "point: { x: 3, y: 4 };" }, { "id": "c2", "code": "point.x" }])
}

#[test]
fn an_answer_streams_its_thinking_and_text_and_sends_the_key() {
    let s = setup(vec![answer("Let me see.", "The cell c2 shows 3.")], |_| {});
    let evs = run(&s, &chat_req("a", cells(), "what does cell 2 show?"));
    let thinking: String = of(&evs, "thinking")
        .iter()
        .map(|v| v["text"].as_str().unwrap())
        .collect();
    assert_eq!(thinking, "Let me see.");
    let text: String = of(&evs, "text")
        .iter()
        .map(|v| v["text"].as_str().unwrap())
        .collect();
    assert_eq!(text, "The cell c2 shows 3.");
    let done = of(&evs, "done");
    assert_eq!(done.len(), 1);
    assert_eq!(done[0]["text"], "The cell c2 shows 3.");
    assert!(of(&evs, "error").is_empty(), "{evs:?}");
    let seen = s.mock.seen.lock().unwrap();
    assert_eq!(seen[0].1, format!("Bearer {KEY}"));
    let req = &seen[0].0;
    assert_eq!(req["stream"], true);
    assert_eq!(req["temperature"], 1.0);
    assert_eq!(req["top_k"], 20);
    assert_eq!(req["chat_template_kwargs"]["reasoning_effort"], "medium");
    assert!(req["tools"].as_array().unwrap().len() >= 10);
    // the notebook, with what each cell gives, is in the person's message
    let user = req["messages"].as_array().unwrap().last().unwrap()["content"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        user.contains("id c1") && user.contains("gives: 3"),
        "{user}"
    );
}

#[test]
fn a_checked_change_is_sent_to_be_made() {
    let edit = json!({ "edits": [{ "cell_id": "c1", "new_text": "point: { x: 3, y: 4, doubled: x * 2 };" }] }).to_string();
    let prop = json!({ "cell_id": "c1", "new_text": "point: { x: 3, y: 4, doubled: x * 2 };", "why": "adds a field doubling x" }).to_string();
    let s = setup(
        vec![
            call("run_cells", &edit),
            call("propose_edit", &prop),
            answer("done", "I added `doubled`."),
        ],
        |_| {},
    );
    let evs = run(&s, &chat_req("b", cells(), "add a field doubling x"));
    assert!(of(&evs, "error").is_empty(), "{evs:?}");
    let results = of(&evs, "tool_result");
    assert_eq!(results.len(), 2);
    assert_eq!(results[0]["ok"], true, "{:?}", results[0]);
    let props = of(&evs, "proposal");
    assert_eq!(props.len(), 1);
    let p = props[0];
    assert_eq!(p["kind"], "edit");
    assert_eq!(p["cell_id"], "c1");
    assert_eq!(p["old_text"], "point: { x: 3, y: 4 };");
    assert_eq!(p["check"]["ok"], true, "{p}");
    // the run's results went back to the model
    let seen = s.mock.seen.lock().unwrap();
    let msgs = seen[1].0["messages"].as_array().unwrap().clone();
    let tool = msgs.iter().find(|m| m["role"] == "tool").unwrap();
    assert!(
        tool["content"].as_str().unwrap().contains("cell 1 (id c1)"),
        "{tool}"
    );
    assert!(
        msgs.iter()
            .any(|m| m["role"] == "assistant"
                && m["tool_calls"][0]["function"]["name"] == "run_cells")
    );
    let done = of(&evs, "done")[0];
    assert_eq!(done["proposals"], 1);
    assert!(done["history"]
        .as_str()
        .unwrap()
        .contains("(changed: edit c1"));
}

#[test]
fn a_change_that_breaks_the_notebook_says_so() {
    let prop = json!({ "cell_id": "c2", "new_text": "point.z", "why": "reads z" }).to_string();
    let s = setup(
        vec![call("propose_edit", &prop), answer("", "Proposed.")],
        |_| {},
    );
    let evs = run(&s, &chat_req("c", cells(), "read z"));
    let p = of(&evs, "proposal")[0];
    assert_eq!(p["check"]["ok"], false, "{p}");
    let r = of(&evs, "tool_result")[0];
    assert!(
        r["text"]
            .as_str()
            .unwrap()
            .contains("errors they did not before"),
        "{r}"
    );
}

#[test]
fn nearly_json_arguments_are_repaired_and_broken_ones_answered() {
    // raw line ends inside the text and no closing brace: repaired
    let s = setup(
        vec![
            call("read_cell", "{\"cell_id\": \"c1\""),
            call("read_cell", "this is not json"),
            call("read_cell", "nor this"),
            answer("", "x"),
        ],
        |_| {},
    );
    let evs = run(&s, &chat_req("d", cells(), "look"));
    let results = of(&evs, "tool_result");
    assert_eq!(results[0]["ok"], true, "{:?}", results[0]);
    assert!(results[0]["text"]
        .as_str()
        .unwrap()
        .contains("point: { x: 3, y: 4 };"));
    assert_eq!(results[1]["ok"], false);
    assert!(results[1]["text"]
        .as_str()
        .unwrap()
        .contains("not valid JSON"));
    // twice in a row: the turn ends, plainly
    let err = of(&evs, "error");
    assert!(
        err[0]["message"]
            .as_str()
            .unwrap()
            .contains("not valid twice"),
        "{err:?}"
    );
    // a broken call goes back to the model as `{}`, which the template can read
    let seen = s.mock.seen.lock().unwrap();
    let msgs = seen[2].0["messages"].as_array().unwrap();
    let a = msgs
        .iter()
        .filter(|m| m["role"] == "assistant")
        .nth(1)
        .unwrap();
    assert_eq!(a["tool_calls"][0]["function"]["arguments"], "{}");
}

#[test]
fn calls_outside_the_schema_are_refused() {
    let s = setup(
        vec![
            call("read_file", "{\"path\": \"/etc/passwd\"}"),
            call("read_cell", "{\"cell_id\": 7}"),
            answer("", "ok"),
        ],
        |_| {},
    );
    let evs = run(&s, &chat_req("e", cells(), "look"));
    let results = of(&evs, "tool_result");
    assert!(
        results[0]["text"]
            .as_str()
            .unwrap()
            .contains("no tool named"),
        "{results:?}"
    );
    assert!(
        results[1]["text"]
            .as_str()
            .unwrap()
            .contains("must be a text"),
        "{results:?}"
    );
}

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    use super::*;

    #[test]
    #[ignore = "slow: the full tier"]
    fn a_server_still_loading_is_waited_for() {
        let loading =
            "{\"error\":{\"code\":503,\"message\":\"Loading model\",\"type\":\"unavailable_error\"}}"
                .to_string();
        let s = setup(
            vec![Reply::Status(503, loading), answer("", "awake")],
            |_| {},
        );
        let evs = run(&s, &chat_req("f", cells(), "hi"));
        assert!(
            of(&evs, "status").iter().any(
                |v| v["state"] == "waking" && v["text"].as_str().unwrap().contains("Loading model")
            ),
            "{evs:?}"
        );
        assert_eq!(of(&evs, "done")[0]["text"], "awake");
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn a_server_that_never_answers_is_given_up() {
        let s = setup(vec![Reply::Hang(Duration::from_secs(8))], |c| {
            c.timeouts.first_token = Duration::from_secs(1)
        });
        let t = Instant::now();
        let evs = run(&s, &chat_req("g", cells(), "hi"));
        assert!(t.elapsed() < Duration::from_secs(5));
        let err = of(&evs, "error");
        assert!(
            err[0]["message"]
                .as_str()
                .unwrap()
                .contains("took too long"),
            "{err:?}"
        );
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn a_server_that_is_not_running_is_said_plainly() {
        // a port nothing listens on
        let free = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let s = setup(vec![], |c| {
            c.url = format!("http://127.0.0.1:{free}");
            c.wake_for = Duration::from_secs(2);
        });
        let evs = run(&s, &chat_req("h", cells(), "hi"));
        let err = of(&evs, "error");
        assert!(
            err[0]["message"]
                .as_str()
                .unwrap()
                .contains("docker compose"),
            "{err:?}"
        );
        let st = s.asst.status(&Request {
            session: Some("h".into()),
            ..Request::default()
        });
        assert_eq!(st["state"], "offline");
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn a_browser_gone_does_not_stop_the_turn() {
        let s = setup(vec![slow(60, Duration::from_millis(50))], |_| {});
        let t = start(&s, &chat_req("i", cells(), "think")).unwrap();
        let began = Instant::now();
        let mut out = Leaving(Vec::new(), Instant::now());
        listen_on(&s, "i", t, 0, &mut out);
        // the stream ends when the browser goes …
        assert!(began.elapsed() < Duration::from_secs(3), "{:?}", began.elapsed());
        assert_eq!(turn_of(&s, "i")["running"], true);
        // … and the turn goes on to its end, the model's answer whole
        assert!(until(15, || turn_of(&s, "i")["running"] == false));
        assert!(!s.mock.client_left.load(Ordering::SeqCst));
        let evs = listen(&s, "i", t, 0);
        let (_, kind, done) = evs.last().unwrap();
        assert_eq!(kind, "done");
        assert_eq!(done["text"], "Finished.");
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn a_stream_broken_again_and_again_gives_every_event_once() {
        let s = setup(vec![slow(80, Duration::from_millis(20))], |_| {});
        let t = start(&s, &chat_req("q", cells(), "think")).unwrap();
        let mut got: Vec<(u64, String, Value)> = Vec::new();
        let mut breaks = 0;
        loop {
            let after = got.last().map_or(0, |e| e.0);
            // each stream breaks after a few hundred bytes, often in the middle of an event
            let mut out = Breaking(Vec::new(), 300 + 37 * breaks);
            listen_on(&s, "q", t, after, &mut out);
            let evs = numbered(&out.0);
            got.extend(evs);
            if got.last().is_some_and(|e| e.1 == "done") {
                break;
            }
            breaks += 1;
            assert!(breaks < 500, "{got:?}");
            std::thread::sleep(Duration::from_millis(30));
        }
        assert!(breaks > 2, "the stream should have broken a few times: {breaks}");
        // the numbers go 1, 2, 3, … with none missing and none twice
        for (k, e) in got.iter().enumerate() {
            assert_eq!(e.0, k as u64 + 1, "{got:?}");
        }
        let thinking: String = got
            .iter()
            .filter(|e| e.1 == "thinking")
            .map(|e| e.2["text"].as_str().unwrap())
            .collect();
        assert_eq!(thinking, steps_text(80));
        // read again from the start: the same events
        assert_eq!(listen(&s, "q", t, 0), got);
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn a_finished_turn_is_forgotten_after_a_while() {
        let s = setup(vec![answer("", "hi")], |c| {
            c.keep_for = Duration::from_millis(800)
        });
        let t = start(&s, &chat_req("x", cells(), "hi")).unwrap();
        assert_eq!(listen(&s, "x", t, 0).last().unwrap().1, "done");
        assert_eq!(turn_of(&s, "x")["turn"], t);
        std::thread::sleep(Duration::from_millis(1000));
        assert_eq!(turn_of(&s, "x")["turn"], Value::Null);
        let (code, v) = answer_of(
            &s,
            &get_req("x", "/api/assistant/events", &format!("turn={t}&after=0")),
        );
        assert_eq!(code, 404);
        assert!(v["error"].as_str().unwrap().contains("no longer kept"));
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn stop_ends_a_turn_and_one_turn_runs_per_session() {
        let s = setup(vec![slow_answer()], |_| {});
        let t = start(&s, &chat_req("j", cells(), "think")).unwrap();
        std::thread::sleep(Duration::from_millis(500));
        // a second request of the same session is refused while the first runs
        let e = start(&s, &chat_req("j", cells(), "again")).unwrap_err();
        assert_eq!(e.0, 409);
        assert!(e.1.contains("already has a request running"), "{e:?}");
        let (_, v) = answer_of(
            &s,
            &Request {
                method: "POST".into(),
                path: "/api/assistant/stop".into(),
                session: Some("j".into()),
                ..Request::default()
            },
        );
        assert_eq!(v["stopped"], true);
        let began = Instant::now();
        let evs: Vec<(String, Value)> = listen(&s, "j", t, 0)
            .into_iter()
            .map(|(_, k, v)| (k, v))
            .collect();
        assert!(began.elapsed() < Duration::from_secs(3));
        assert_eq!(of(&evs, "error")[0]["message"], "stopped");
        // the model's answer was given up too
        assert!(until(5, || s.mock.client_left.load(Ordering::SeqCst)));
        // and the session may ask again
        assert!(until(5, || turn_of(&s, "j")["running"] == false));
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn the_queue_and_the_turns_kept_are_bounded() {
        let s = setup(
            vec![slow(40, Duration::from_millis(50)), answer("", "second")],
            |c| {
                c.max_queue = 1;
                c.max_kept = 3;
            },
        );
        let a = start(&s, &chat_req("k1", cells(), "first")).unwrap();
        assert!(until(5, || s.asst.status(&Request::default())["busy"] == true));
        let b = start(&s, &chat_req("k2", cells(), "second")).unwrap();
        // the queue holds one: a third is refused, plainly
        let e = start(&s, &chat_req("k3", cells(), "third")).unwrap_err();
        assert_eq!(e.0, 429);
        assert!(e.1.contains("requests are waiting"), "{e:?}");
        let evs: Vec<(String, Value)> = listen(&s, "k2", b, 0)
            .into_iter()
            .map(|(_, k, v)| (k, v))
            .collect();
        assert!(
            of(&evs, "status")
                .iter()
                .any(|v| v["state"] == "queued" && v["position"] == 1),
            "{evs:?}"
        );
        assert_eq!(of(&evs, "done")[0]["text"], "second");
        assert_eq!(listen(&s, "k1", a, 0).last().unwrap().1, "done");
        // three sessions' turns are kept (k3 was refused, so it has none); a fourth session
        // is refused while they are kept
        start(&s, &chat_req("k3", cells(), "x")).unwrap();
        let e = start(&s, &chat_req("k4", cells(), "x")).unwrap_err();
        assert_eq!(e.0, 503, "{e:?}");
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn a_newer_stream_of_a_turn_pushes_out_the_oldest() {
        let s = setup(vec![slow(60, Duration::from_millis(50))], |c| {
            c.max_streams_per_turn = 1
        });
        let t = start(&s, &chat_req("w", cells(), "think")).unwrap();
        let s = Arc::new(s);
        let s2 = s.clone();
        let first = std::thread::spawn(move || {
            let began = Instant::now();
            listen(&s2, "w", t, 0);
            began.elapsed()
        });
        std::thread::sleep(Duration::from_millis(500));
        let second = listen(&s, "w", t, 0);
        assert!(first.join().unwrap() < Duration::from_secs(2));
        assert_eq!(second.last().unwrap().1, "done");
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn turns_wait_their_place_in_the_queue() {
        let s = Arc::new(setup(
            vec![
                Reply::Sse(
                    (0..20)
                        .map(|k| delta(json!({ "content": format!("{k} ") })))
                        .chain([finish("stop")])
                        .collect(),
                    Duration::from_millis(50),
                ),
                answer("", "second"),
            ],
            |_| {},
        ));
        let s2 = s.clone();
        let h = std::thread::spawn(move || run(&s2, &chat_req("k1", cells(), "first")));
        std::thread::sleep(Duration::from_millis(400));
        let evs = run(&s, &chat_req("k2", cells(), "second"));
        assert!(
            of(&evs, "status")
                .iter()
                .any(|v| v["state"] == "queued" && v["position"] == 1),
            "{evs:?}"
        );
        assert_eq!(of(&evs, "done")[0]["text"], "second");
        let first = h.join().unwrap();
        assert!(of(&first, "error").is_empty());
    }
}

/// A browser that goes away after a while.
struct Leaving(Vec<u8>, Instant);
impl Write for Leaving {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
impl Conn for Leaving {
    fn gone(&mut self) -> bool {
        self.1.elapsed() > Duration::from_millis(600)
    }
}

/// A connection that breaks after so many bytes (a phone put to sleep mid-answer).
struct Breaking(Vec<u8>, usize);
impl Write for Breaking {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        if self.1 == 0 {
            return Err(std::io::ErrorKind::BrokenPipe.into());
        }
        let n = b.len().min(self.1);
        self.1 -= n;
        self.0.extend_from_slice(&b[..n]);
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
impl Conn for Breaking {}

/// Thinking in `n` pieces (`step 0 step 1 …`), a pause before each, then an answer.
fn slow(n: usize, pause: Duration) -> Reply {
    Reply::Sse(
        (0..n)
            .map(|k| delta(json!({ "reasoning_content": format!("step {k} ") })))
            .chain([delta(json!({ "content": "Finished." })), finish("stop")])
            .collect(),
        pause,
    )
}
fn slow_answer() -> Reply {
    slow(200, Duration::from_millis(50))
}
fn steps_text(n: usize) -> String {
    (0..n).map(|k| format!("step {k} ")).collect()
}

/// Waits for `f`, a few seconds at most.
fn until(secs: u64, f: impl Fn() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    f()
}

fn turn_of(s: &Setup, session: &str) -> Value {
    answer_of(s, &get_req(session, "/api/assistant/turn", "")).1
}

#[test]
fn a_turn_runs_to_its_end_with_no_one_listening_and_a_reload_finds_it() {
    let prop = json!({ "cell_id": "c1", "new_text": "point: { x: 3, y: 4, doubled: x * 2 };", "why": "adds a field doubling x" }).to_string();
    let s = setup(
        vec![call("propose_edit", &prop), answer("done", "I added `doubled`.")],
        |_| {},
    );
    let t = start(&s, &chat_req("r", cells(), "add a field doubling x")).unwrap();
    // nobody reads it; it ends anyway
    assert!(until(30, || turn_of(&s, "r")["running"] == false));
    assert_eq!(s.mock.seen.lock().unwrap().len(), 2);
    // a page loaded again asks for the session's turn, and reads it from the start
    let info = turn_of(&s, "r");
    assert_eq!(info["turn"], t);
    assert_eq!(info["message"], "add a field doubling x");
    let st = s.asst.status(&Request {
        session: Some("r".into()),
        ..Request::default()
    });
    assert_eq!(st["turn"], t);
    assert_eq!(st["running_here"], false);
    let evs: Vec<(String, Value)> = listen(&s, "r", t, 0)
        .into_iter()
        .map(|(_, k, v)| (k, v))
        .collect();
    let props = of(&evs, "proposal");
    assert_eq!(props.len(), 1);
    assert_eq!(props[0]["check"]["ok"], true);
    assert_eq!(of(&evs, "done")[0]["text"], "I added `doubled`.");
    // another session cannot read it
    let (code, _) = answer_of(
        &s,
        &get_req("other", "/api/assistant/events", &format!("turn={t}&after=0")),
    );
    assert_eq!(code, 404);
    assert_eq!(turn_of(&s, "other")["turn"], Value::Null);
}

#[test]
fn an_empty_answer_is_asked_again() {
    // all thinking and no answer (out of room), then an answer
    let s = setup(
        vec![
            Reply::Sse(
                vec![
                    delta(json!({ "reasoning_content": "hm" })),
                    finish("length"),
                ],
                Duration::from_millis(1),
            ),
            answer("", "Here it is."),
        ],
        |_| {},
    );
    let evs = run(&s, &chat_req("y", cells(), "hi"));
    assert!(of(&evs, "error").is_empty(), "{evs:?}");
    assert!(of(&evs, "status").iter().any(|v| v["state"] == "retrying"));
    assert_eq!(of(&evs, "done")[0]["text"], "Here it is.");
    let seen = s.mock.seen.lock().unwrap();
    let last = seen[1].0["messages"].as_array().unwrap().last().unwrap().clone();
    assert!(last["content"].as_str().unwrap().contains("ran out of room"), "{last}");
}

#[test]
fn a_run_with_a_bad_edit_is_a_result_the_model_can_fix() {
    let bad = json!({ "edits": [{ "cell_id": "c1", "new_text": "point: { x: 3, y: 4, doubled = x * 2 };" }] }).to_string();
    let good = json!({ "edits": [{ "cell_id": "c1", "new_text": "point: { x: 3, y: 4, doubled: x * 2 };" }] }).to_string();
    let s = setup(
        vec![
            call("run_cells", &bad),
            call("run_cells", &good),
            answer("", "fixed"),
        ],
        |_| {},
    );
    let evs = run(&s, &chat_req("z", cells(), "add doubled"));
    assert!(of(&evs, "error").is_empty(), "{evs:?}");
    let r = of(&evs, "tool_result");
    assert_eq!(r[0]["ok"], false, "{:?}", r[0]);
    let text = r[0]["text"].as_str().unwrap();
    assert!(text.contains("errors they did not give before"), "{text}");
    // the error is the statement's own (the REPL reports the error that got further into the
    // line), so it says what is wrong inside it, not "unexpected `:` after the expression"
    assert!(text.contains("found `=`") && text.contains("`name: set`"), "{text}");
    assert!(!text.contains("after the expression"), "{text}");
    assert_eq!(r[1]["ok"], true, "{:?}", r[1]);
    assert_eq!(of(&evs, "done")[0]["text"], "fixed");
}

#[test]
fn the_step_limit_ends_a_turn_that_never_answers() {
    let s = setup((0..5).map(|_| call("read_cells", "{}")).collect(), |c| {
        c.max_steps = 3
    });
    let evs = run(&s, &chat_req("l", cells(), "loop"));
    assert_eq!(s.mock.seen.lock().unwrap().len(), 3);
    assert!(of(&evs, "error")[0]["message"]
        .as_str()
        .unwrap()
        .contains("stopped after 3 steps"));
    assert_eq!(of(&evs, "done")[0]["reason"], "step limit");
    // the last step was told it was the last
    let seen = s.mock.seen.lock().unwrap();
    let last = seen[2].0["messages"].as_array().unwrap().iter().any(|m| {
        m["content"]
            .as_str()
            .is_some_and(|c| c.contains("one step left"))
    });
    assert!(last);
}

#[test]
fn new_cells_and_deletes_are_made() {
    let new = json!({ "after_id": "c1", "text": "point.y", "why": "shows y" }).to_string();
    let fix =
        json!({ "cell_id": "new1", "new_text": "point.y + 1", "why": "shows y + 1" }).to_string();
    let del = json!({ "cell_id": "2", "why": "not needed" }).to_string();
    let s = setup(
        vec![
            call("propose_new_cell", &new),
            call("propose_edit", &fix),
            call("propose_delete", &del),
            answer("", "done"),
        ],
        |_| {},
    );
    let evs = run(&s, &chat_req("m", cells(), "show y"));
    let props = of(&evs, "proposal");
    assert_eq!(props.len(), 3);
    assert_eq!(props[0]["kind"], "new");
    assert_eq!(props[0]["after_id"], "c1");
    // the edit of the new cell changed that change (same pid)
    assert_eq!(props[1]["pid"], props[0]["pid"]);
    assert_eq!(props[1]["text"], "point.y + 1");
    assert_eq!(props[2]["kind"], "delete");
    assert_eq!(props[2]["cell_id"], "c2");
    assert!(props.iter().all(|p| p["check"]["ok"] == true), "{props:?}");
}

/// There is no approval: the model is told a change is made at once, the tool's answer says
/// it was made, and for the rest of the turn the tools read the notebook with it.
#[test]
fn a_change_is_made_at_once_and_the_tools_see_it() {
    let prop = json!({ "cell_id": "c1", "new_text": "point: { x: 30, y: 4 };", "why": "x is 30" }).to_string();
    let new = json!({ "after_id": "c1", "text": "point.x + 1", "why": "shows x + 1" }).to_string();
    let s = setup(
        vec![
            call("propose_edit", &prop),
            call("propose_new_cell", &new),
            call("read_cells", "{}"),
            call("read_cell", "{\"cell_id\": \"new1\"}"),
            call("run_cells", "{}"),
            // the same text again: nothing would change
            call("propose_edit", &prop),
            answer("", "done"),
        ],
        |_| {},
    );
    let evs = run(&s, &chat_req("at-once", cells(), "make x 30"));
    let r = of(&evs, "tool_result");
    let text = |k: usize| r[k]["text"].as_str().unwrap().to_string();
    assert!(text(0).starts_with("change p1 made; the notebook runs with it"), "{}", text(0));
    assert!(text(1).contains("the new cell's id is new1 for the rest of this answer"), "{}", text(1));
    assert!(text(2).contains("point: { x: 30, y: 4 };") && text(2).contains("(id new1)"), "{}", text(2));
    assert!(text(3).contains("point.x + 1") && text(3).contains("31"), "{}", text(3));
    assert!(text(4).contains("(id new1)") && text(4).contains("31"), "{}", text(4));
    assert_eq!(r[5]["ok"], false);
    assert!(text(5).contains("nothing would change"), "{}", text(5));
    assert_eq!(of(&evs, "proposal").len(), 2);
    // what the model is told: nowhere that a change waits for the person
    // (its own words: the pages of the book that follow in the prompt are not about this)
    let prompt = graph_web::assistant::system_prompt();
    let own = prompt.split("The language, from the book:").next().unwrap();
    let told = format!("{own}{}", graph_web::assistant::tools::schemas());
    for word in ["accept", "Accept", "reject", "until the person"] {
        assert!(!told.contains(word), "the model is still told of {word:?}");
    }
    assert!(told.contains("at once"));
}

#[test]
fn the_book_and_library_tools_answer() {
    let s = setup(
        vec![
            call("search_book", "{\"query\": \"match arms\"}"),
            call("read_book", "{\"page\": \"match\"}"),
            call("read_library_entry", "{\"name\": \"split\"}"),
            answer("", "ok"),
        ],
        |_| {},
    );
    let evs = run(&s, &chat_req("n", cells(), "how does match work?"));
    let r = of(&evs, "tool_result");
    assert!(r[0]["text"].as_str().unwrap().contains("match/"));
    assert!(r[1]["text"].as_str().unwrap().starts_with("match (Match)"));
    assert!(r[2]["text"].as_str().unwrap().contains("parts"));
}

#[test]
fn what_is_sent_is_checked() {
    let s = setup(vec![], |_| {});
    let bad = |body: &str| {
        let r = Request {
            method: "POST".into(),
            path: "/api/assistant/chat".into(),
            body: body.into(),
            session: Some("o".into()),
            ..Request::default()
        };
        let evs = run(&s, &r);
        of(&evs, "error")[0]["message"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert!(bad("not json").contains("not JSON"));
    assert!(bad(&json!({ "message": "" }).to_string()).contains("write what"));
    assert!(bad(&json!({ "message": "x".repeat(9000) }).to_string()).contains("longer than"));
    assert!(bad(
        &json!({ "message": "x", "cells": [{ "id": "a", "code": "" }, { "id": "a", "code": "" }] })
            .to_string()
    )
    .contains("own short id"));
    assert!(s.mock.seen.lock().unwrap().is_empty());
}

#[test]
fn the_panel_is_served_and_the_key_is_needed() {
    let s = setup(vec![], |c| c.key_file = None);
    let mut out = Vec::new();
    s.asst.handle(
        &s.app,
        &Request {
            method: "GET".into(),
            path: "/assistant.js".into(),
            ..Request::default()
        },
        &mut out,
    );
    let js = String::from_utf8_lossy(&out);
    assert!(js.contains("text/javascript") && js.contains("graphAssistant"));
    assert!(Assistant::owns("/api/assistant/chat") && !Assistant::owns("/api/notebook"));
    assert!(graph_web::PAGE.contains("/assistant.js") && graph_web::PAGE.contains("\"assistant\""));
    let st = s.asst.status(&Request::default());
    assert_eq!(st["state"], "no_key");
    let evs = run(&s, &chat_req("p", cells(), "hi"));
    assert!(of(&evs, "error")[0]["message"]
        .as_str()
        .unwrap()
        .contains("NEWLANG_LLM_KEY_FILE"));
    // with a key, the mock answers ready
    let s = setup(vec![], |_| {});
    assert_eq!(s.asst.status(&Request::default())["state"], "ready");
}

/// Against the real model (`NEWLANG_LLM_KEY_FILE` set, the container up): asked for a field
/// doubling x, it proposes a change the sandbox runs. Prints the transcript.
#[test]
#[ignore]
fn real_model_proposes_a_field() {
    let mut args = Vec::new();
    let cfg = Config::from_env_and_args(&mut args);
    assert!(cfg.key_file.is_some(), "set NEWLANG_LLM_KEY_FILE");
    let app = App::with_worker(Limits::default(), env!("CARGO_BIN_EXE_graph-web"));
    let asst = Assistant::new(cfg);
    let cells =
        json!([{ "id": "c1", "code": "point: { x: 3, y: 4 };" }, { "id": "c2", "code": "point" }]);
    let t = Instant::now();
    let (app, asst) = (Arc::new(app), Arc::new(asst));
    let mut out = Vec::new();
    asst.handle(&app, &chat_req("real", cells, "add a field doubling x"), &mut out);
    let text = String::from_utf8_lossy(&out).to_string();
    let turn: u64 = serde_json::from_str::<Value>(text.split_once("\r\n\r\n").unwrap().1)
        .unwrap()["turn"]
        .as_u64()
        .expect("a turn");
    let mut out = Vec::new();
    asst.handle(
        &app,
        &get_req("real", "/api/assistant/events", &format!("turn={turn}&after=0")),
        &mut out,
    );
    let evs = events(&out);
    let thinking: usize = of(&evs, "thinking")
        .iter()
        .map(|v| v["text"].as_str().unwrap().len())
        .sum();
    println!("thinking: {thinking} characters; {:?} in all", t.elapsed());
    for (k, v) in &evs {
        match k.as_str() {
            "thinking" | "text" | "status" => {}
            _ => println!("{k}: {v}"),
        }
    }
    let props = of(&evs, "proposal");
    assert!(!props.is_empty(), "no proposal");
    assert!(
        props.iter().any(|p| p["check"]["ok"] == true),
        "no proposal the sandbox runs"
    );
}

#[allow(dead_code)]
fn unused(m: &Mock) -> usize {
    m.replies.lock().unwrap().len()
}
