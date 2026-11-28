//! The Codex provider, without Codex: `docker` is `tests/codex/fake-docker.sh`, which
//! records how it was run and plays back recorded `codex exec --json` output, calling the
//! notebook's MCP server (graph-web's sandbox port) as Codex does. Checked: the container's
//! command (sandbox flags, no token on it, `resume` of the recorded thread for a follow-up
//! and only for the session that started it), the MCP server (its tools, results as the
//! local model's tools give them, the token), the events a turn gives, Stop, the picker's
//! options, and the CONNECT allowlist.

use graph_web::assistant::codex::{self, mcp_reply, translate, Out};
use graph_web::assistant::settings::{self, Settings};
use graph_web::assistant::{tools, Assistant, Config};
use graph_web::{App, Limits, Request};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The thread of the recorded turn (`codex/turn-1.jsonl`: a real `codex exec --json` run,
/// recorded with `NEWLANG_CODEX_RECORD`, with `CALL` lines where Codex called the tools).
const THREAD: &str = "01a207fd-3617-75b2-adf3-e64e1bfa1761";

struct Setup {
    app: Arc<App>,
    asst: Arc<Assistant>,
    dir: PathBuf,
    listen: String,
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn setup(name: &str, scripts: &[(&str, &str)]) -> Setup {
    let dir = std::env::temp_dir().join(format!("graph-web-codex-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("home")).unwrap();
    // a stand-in for the login file (the fake never reads it)
    std::fs::write(dir.join("auth.json"), "{}").unwrap();
    std::fs::write(dir.join("models.json"), include_str!("../codex/models.json")).unwrap();
    for (file, text) in scripts {
        std::fs::write(dir.join(file), text).unwrap();
    }
    // `docker`: the fake, told where this test's files are
    let fake = dir.join("docker");
    std::fs::write(
        &fake,
        format!(
            "#!/bin/sh\nFAKE_DOCKER_DIR='{}' exec '{}' \"$@\"\n",
            dir.display(),
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/codex/fake-docker.sh")
                .display()
        ),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let listen = format!("127.0.0.1:{}", free_port());
    let codex = settings::Codex {
        label: "Codex".into(),
        docker: fake.display().to_string(),
        image: "newlang-codex:test".into(),
        network: "newlang-codex".into(),
        listen: listen.clone(),
        home: dir.join("home"),
        auth_file: dir.join("auth.json"),
        allow_hosts: vec!["chatgpt.com".into(), "openai.com".into()],
        models: vec!["gpt-cfg".into()],
        default_model: "gpt-cfg".into(),
        efforts: vec!["low".into(), "high".into()],
        default_effort: "low".into(),
        memory: "1g".into(),
        cpus: "1".into(),
        pids: 64,
        max_running: 2,
        turn_time: Duration::from_secs(120),
    };
    let cfg = Config {
        settings: Settings {
            default_provider: "codex".into(),
            codex: Some(codex),
            ..Settings::default()
        },
        ..Config::default()
    };
    let asst = Arc::new(Assistant::new(cfg));
    asst.serve_sandbox().unwrap();
    let app = Arc::new(App::with_worker(
        Limits::default(),
        env!("CARGO_BIN_EXE_graph-web"),
    ));
    Setup {
        app,
        asst,
        dir,
        listen,
    }
}

fn answer(s: &Setup, req: &Request) -> (u16, Value) {
    let mut out = Vec::new();
    s.asst.handle(&s.app, req, &mut out);
    let text = String::from_utf8_lossy(&out).to_string();
    let (head, body) = text.split_once("\r\n\r\n").expect("an HTTP answer");
    (
        head.split(' ').nth(1).unwrap().parse().unwrap(),
        serde_json::from_str(body).unwrap_or(Value::Null),
    )
}

fn chat(session: &str, message: &str, thread: Option<&str>) -> Request {
    Request {
        method: "POST".into(),
        path: "/api/assistant/chat".into(),
        body: json!({
            "conversation": [], "message": message, "thread": thread,
            "cells": [{ "id": "c1", "code": "point: { x: 3, y: 4 };" }, { "id": "c2", "code": "point.x" }],
            "options": { "provider": "codex", "model": "gpt-a", "effort": "high" },
        })
        .to_string(),
        session: Some(session.into()),
        ..Request::default()
    }
}

fn get(session: &str, path: &str, query: &str) -> Request {
    Request {
        method: "GET".into(),
        path: path.into(),
        query: query.into(),
        session: Some(session.into()),
        ..Request::default()
    }
}

/// Starts a turn and reads its events to the end.
fn run(s: &Setup, req: &Request) -> Vec<(String, Value)> {
    let (code, v) = answer(s, req);
    let turn = v["turn"].as_u64().unwrap_or_else(|| panic!("{code} {v}"));
    events(s, req.session.as_deref().unwrap(), turn)
}

fn events(s: &Setup, session: &str, turn: u64) -> Vec<(String, Value)> {
    let mut out = Vec::new();
    s.asst.handle(
        &s.app,
        &get(
            session,
            "/api/assistant/events",
            &format!("turn={turn}&after=0"),
        ),
        &mut out,
    );
    let text = String::from_utf8_lossy(&out).to_string();
    let body = text.split_once("\r\n\r\n").unwrap().1;
    body.split("\n\n")
        .filter_map(|b| {
            let ev = b.lines().find_map(|l| l.strip_prefix("event: "))?;
            let data = b.lines().find_map(|l| l.strip_prefix("data: "))?;
            Some((ev.to_string(), serde_json::from_str(data).unwrap()))
        })
        .collect()
}

fn of<'a>(evs: &'a [(String, Value)], kind: &str) -> Vec<&'a Value> {
    evs.iter()
        .filter(|(k, _)| k == kind)
        .map(|(_, v)| v)
        .collect()
}

fn read(dir: &Path, file: &str) -> String {
    std::fs::read_to_string(dir.join(file)).unwrap_or_default()
}

/// The picker's options, once the fake has given Codex's list (asked in the background).
fn options(s: &Setup) -> Value {
    let until = Instant::now() + Duration::from_secs(20);
    loop {
        let (_, v) = answer(s, &get("a", "/api/assistant/options", ""));
        if v["providers"][1]["catalog"] == "codex" || Instant::now() > until {
            return v;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

const TURN_1: &str = include_str!("../codex/turn-1.jsonl");
const TURN_2: &str = include_str!("../codex/turn-2.jsonl");

#[test]
fn a_turn_runs_codex_in_the_sandbox_and_a_follow_up_resumes_its_thread() {
    let s = setup(
        "turns",
        &[
            ("script-0.jsonl", TURN_1),
            ("script-1.jsonl", TURN_2),
            ("script-2.jsonl", TURN_1),
        ],
    );
    // the picker: Codex's own list (its listed models, with their efforts)
    let o = options(&s);
    assert_eq!(o["default"], "codex");
    assert_eq!(o["providers"][0]["id"], "local");
    let c = &o["providers"][1];
    assert_eq!(c["catalog"], "codex", "{o}");
    let ids: Vec<&str> = c["models"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["gpt-a", "gpt-b"], "the hidden model is left out");
    assert_eq!(
        c["models"][0]["efforts"],
        json!(["low", "medium", "high", "xhigh"])
    );
    // the status of Codex
    let (_, st) = answer(&s, &get("a", "/api/assistant/status", "provider=codex"));
    assert_eq!(st["state"], "ready", "{st}");

    // the first message: a new thread
    let evs = run(&s, &chat("a", "make point.x 5", None));
    let args = read(&s.dir, "run-0.args");
    let lines: Vec<&str> = args.lines().collect();
    for want in [
        "--read-only",
        "--cap-drop",
        "no-new-privileges",
        "--network",
        "newlang-codex",
        "--json",
        "--ignore-user-config",
    ] {
        assert!(lines.contains(&want), "{want} in {args}");
    }
    assert!(lines.windows(2).any(|w| w == ["--sandbox", "read-only"]));
    assert!(lines.windows(2).any(|w| w == ["-m", "gpt-a"]));
    assert!(lines.contains(&"model_reasoning_effort=\"high\""));
    assert!(lines.windows(2).any(|w| w == ["--disable", "shell_tool"]));
    assert!(
        lines.windows(2).any(|w| w == ["-e", "NEWLANG_TOOLS_TOKEN"]),
        "the token's name only"
    );
    assert!(!lines.contains(&"resume"));
    // two host paths, and only those: the sandbox's home and the login file
    let mounts: Vec<&str> = lines
        .windows(2)
        .filter(|w| w[0] == "-v")
        .map(|w| w[1])
        .collect();
    assert_eq!(mounts.len(), 2, "{mounts:?}");
    assert!(
        mounts[0].ends_with("/home:/codex:rw")
            && mounts[1].ends_with("/auth.json:/codex/auth.json:rw"),
        "{mounts:?}"
    );
    assert_eq!(
        read(&s.dir, "run-0.token").trim(),
        "yes",
        "the token comes in the environment"
    );
    assert!(read(&s.dir, "run-0.prompt").contains("make point.x 5"));
    assert!(read(&s.dir, "run-0.prompt").contains("point: { x: 3, y: 4 };"));

    // the MCP server: its tools, and what they gave
    let mcp = read(&s.dir, "run-0.mcp");
    let answers: Vec<Value> = mcp
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    assert_eq!(
        answers[0]["result"]["serverInfo"]["name"],
        "newlang-notebook"
    );
    let listed: Vec<String> = answers[1]["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(listed, tools::names());
    let run_cells = answers
        .iter()
        .find(|a| a["id"] == 3)
        .expect("run_cells answered");
    assert_eq!(run_cells["result"]["isError"], false);
    assert!(
        run_cells["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("cell 2 (id c2): gives: 5"),
        "{run_cells}"
    );

    // the events: Codex's reasoning and message, the tools as graph-web ran them, the
    // change checked in the worker, and the thread in `done`
    let calls: Vec<&str> = of(&evs, "tool_call")
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(calls, ["read_cells", "run_cells", "propose_edit"]);
    assert!(
        of(&evs, "tool_result").iter().all(|r| r["ok"] == true),
        "{evs:?}"
    );
    let p = of(&evs, "proposal");
    assert_eq!(p.len(), 1);
    assert_eq!(p[0]["cell_id"], "c1");
    assert_eq!(p[0]["check"]["ok"], true);
    let done = of(&evs, "done")[0];
    assert_eq!(done["thread"], THREAD);
    assert_eq!(done["model"], "gpt-a");
    assert!(done["text"]
        .as_str()
        .unwrap()
        .contains("set `point.x` to 5"));
    assert!(done["history"]
        .as_str()
        .unwrap()
        .contains("(changed: edit c1"));
    assert!(of(&evs, "error").is_empty(), "{evs:?}");

    // a follow-up with the thread: `codex exec resume <thread>`, told the notebook may have
    // changed
    let evs = run(&s, &chat("a", "and y to 6", Some(THREAD)));
    let args = read(&s.dir, "run-1.args");
    let lines: Vec<&str> = args.lines().collect();
    let k = lines.iter().position(|l| *l == "resume").expect("resume");
    assert_eq!(lines[k - 1], "exec");
    assert_eq!(lines[lines.len() - 2], THREAD);
    assert_eq!(lines[lines.len() - 1], "-");
    let prompt = read(&s.dir, "run-1.prompt");
    assert!(
        prompt.starts_with("(The notebook may have changed"),
        "{prompt}"
    );
    assert!(prompt.contains("and y to 6"));
    assert_eq!(of(&evs, "done")[0]["thread"], THREAD);

    // another session cannot resume that thread: it starts its own
    let _ = run(&s, &chat("b", "hello", Some(THREAD)));
    let args = read(&s.dir, "run-2.args");
    assert!(
        !args.lines().any(|l| l == "resume" || l == THREAD),
        "{args}"
    );
}

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    use super::*;

    #[test]
    #[ignore = "slow: the full tier"]
    fn stop_kills_the_container() {
        let s = setup("stop", &[("script.jsonl", "{\"type\":\"thread.started\",\"thread_id\":\"019ab0c1-5d2e-7f30-8a41-5b6c7d8e9f01\"}\nSLEEP\n")]);
        options(&s);
        let (_, v) = answer(&s, &chat("a", "wait", None));
        let turn = v["turn"].as_u64().unwrap();
        std::thread::sleep(Duration::from_millis(800));
        let (_, st) = answer(
            &s,
            &Request {
                method: "POST".into(),
                path: "/api/assistant/stop".into(),
                session: Some("a".into()),
                ..Request::default()
            },
        );
        assert_eq!(st["stopped"], true);
        let evs = events(&s, "a", turn);
        assert_eq!(of(&evs, "error")[0]["message"], "stopped");
        assert!(read(&s.dir, "kills").contains(&format!("kill newlang-codex-{turn}")));
    }
}

#[test]
fn the_sandbox_port_wants_the_turns_token_and_tunnels_only_to_allowed_hosts() {
    let s = setup("port", &[]);
    let ask = |raw: &str| {
        let mut c = TcpStream::connect(&s.listen).unwrap();
        c.write_all(raw.as_bytes()).unwrap();
        let mut out = String::new();
        let _ = c.read_to_string(&mut out);
        out
    };
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
    let no_token = ask(&format!(
        "POST /mcp HTTP/1.1\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    ));
    assert!(no_token.starts_with("HTTP/1.1 401"), "{no_token}");
    let wrong = ask(&format!(
        "POST /mcp HTTP/1.1\r\nAuthorization: Bearer {}\r\nContent-Length: {}\r\n\r\n{body}",
        "f".repeat(48),
        body.len()
    ));
    assert!(wrong.starts_with("HTTP/1.1 401"), "{wrong}");
    for host in [
        "example.com:443",
        "chatgpt.com.evil.net:443",
        "chatgpt.com:80",
        "192.168.0.1:22",
    ] {
        let r = ask(&format!("CONNECT {host} HTTP/1.1\r\nHost: {host}\r\n\r\n"));
        assert!(r.starts_with("HTTP/1.1 403"), "{host}: {r}");
    }
    let x = codex::Codex::new(settings::Codex {
        allow_hosts: vec!["openai.com".into()],
        ..test_settings()
    });
    assert!(x.allowed("api.openai.com") && x.allowed("openai.com") && !x.allowed("notopenai.com"));
}

fn test_settings() -> settings::Codex {
    Settings::from_text("[codex]\nimage = \"i\"\nnetwork = \"n\"\nlisten = \"127.0.0.1:1\"\nhome = \"/h\"\nauth_file = \"/a\"\n")
        .unwrap()
        .codex
        .unwrap()
}

#[test]
fn recorded_codex_output_becomes_the_turns_events() {
    let outs: Vec<Out> = TURN_1.lines().flat_map(translate).collect();
    assert_eq!(outs[0], Out::Thread(THREAD.into()));
    assert!(outs
        .iter()
        .any(|o| matches!(o, Out::Text(t) if t.contains("set `point.x` to 5"))));
    // the notebook's tools are logged as graph-web runs them, not from Codex's items
    assert_eq!(outs.iter().filter(|o| matches!(o, Out::Text(_))).count(), 1);
    assert_eq!(
        translate(
            r#"{"type":"item.completed","item":{"id":"item_0","type":"reasoning","text":"**Reading the notebook**"}}"#
        ),
        vec![Out::Thinking("**Reading the notebook**".into())]
    );
    assert!(
        matches!(outs.last(), Some(Out::Completed(u)) if u["output_tokens"].as_u64().is_some())
    );
    assert_eq!(
        translate(r#"{"type":"turn.failed","error":{"message":"usage limit reached"}}"#),
        vec![Out::Failed("usage limit reached".into())]
    );
    assert!(translate("not json").is_empty());
    // the model catalog as `codex debug models` prints it
    let m = codex::parse_catalog(include_str!("../codex/models.json"));
    assert_eq!(m.len(), 2);
    assert_eq!(m[0].default_effort, "low");
}

#[test]
fn the_mcp_server_answers_as_the_protocol_says() {
    let mut seen = Vec::new();
    let mut call = |n: &str, a: &Value| {
        seen.push((n.to_string(), a.clone()));
        Ok(("gives: 3".to_string(), true))
    };
    let init = mcp_reply(r#"{"jsonrpc":"2.0","id":7,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}"#, &mut call).unwrap();
    assert_eq!(init["id"], 7);
    assert_eq!(init["result"]["protocolVersion"], "2025-03-26");
    assert!(mcp_reply(
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        &mut call
    )
    .is_none());
    let r = mcp_reply(r#"{"jsonrpc":"2.0","id":"x","method":"tools/call","params":{"name":"read_cell","arguments":{"cell_id":"c2"}}}"#, &mut call).unwrap();
    assert_eq!(
        r["result"],
        json!({ "content": [{ "type": "text", "text": "gives: 3" }], "isError": false })
    );
    let e = mcp_reply(
        r#"{"jsonrpc":"2.0","id":1,"method":"sampling/createMessage"}"#,
        &mut call,
    )
    .unwrap();
    assert_eq!(e["error"]["code"], -32601);
    drop(call);
    assert_eq!(
        seen,
        vec![("read_cell".to_string(), json!({ "cell_id": "c2" }))]
    );
}
