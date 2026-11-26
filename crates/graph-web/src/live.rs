//! Pages that keep state, clicked in the notebook.
//!
//! A cell whose answer is a component with a contract (`Fields`, `Reducer`, `EventLog`:
//! `html.graph`'s state contracts) is drawn by `graph_html::App` when the notebook runs
//! (`notebook::run_keeping`), and its HTML carries each element's address
//! (`data-graph-key`). The page sends the events of that HTML (`live.js`, with
//! `graph-patch.js`'s reading of an event) to `POST /api/page_event`; they are given to an
//! `App` kept in a child process of its own (`graph-web --page`), and the page is answered
//! with the new HTML, which it morphs into the cell's frame.
//!
//! What the session keeps is the truth: the program the page was drawn from and what its
//! components keep (`App::states`). The child is only where the evaluator stays warm
//! between clicks (mounting a page takes about a second; a click, a few milliseconds). A
//! child that is gone (stopped, out of memory, out of time, or the session's other page
//! clicked) is started again from what the session keeps, and a notebook run draws the page
//! with it again, so the todos typed stay while the program around them is edited.
//!
//! The child is the server's own program, as each compile's worker is: `include` reads only
//! the bundled files, and its memory and processor time are capped.

use super::*;
use std::io::BufRead;

/// The page's side, served at `/live.js`.
pub const SCRIPT: &str = include_str!("live.js");
use std::process::{Child, ChildStdin, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError};

/// The child's side (`graph-web --page`): reads one request a line, answers one line each.
/// `{"mount": {"src", "root", "states", "tabs"}}` mounts the page (the states given back);
/// `{"event": {"target", "name", "value"}}` gives it an event. Each answers
/// `{"html", "states"}` or `{"error"}`.
pub fn page_main() -> i32 {
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(serve)
        .ok()
        .and_then(|h| h.join().ok())
        .unwrap_or(2)
}

/// The memory the child holds now (its resident set), in bytes.
pub(crate) fn resident() -> u64 {
    std::fs::read_to_string("/proc/self/statm")
        .ok()
        .and_then(|s| s.split_whitespace().nth(1)?.parse::<u64>().ok())
        .map_or(0, |pages| pages * 4096)
}

fn serve() -> i32 {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    let mut app: Option<graph_html::app::App> = None;
    // the memory past which the child ends after answering: the evaluator keeps all it has
    // worked out (about 15 MB a click for a page like TodoMVC), so a page clicked for long
    // is mounted afresh by the server, from what the session keeps (`App::restore`)
    let mut fresh = u64::MAX;
    let drawn = |app: &graph_html::app::App| json!({ "html": app.html(), "states": app.states() });
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let request: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
        let answer = if let Some(m) = request.get("mount") {
            let tabs: Vec<(String, String)> = serde_json::from_value(m["tabs"].clone()).unwrap_or_default();
            crate::set_tabs(&tabs);
            let states: Vec<(String, graph_html::app::State)> =
                serde_json::from_value(m["states"].clone()).unwrap_or_default();
            let src = m["src"].as_str().unwrap_or("");
            let root = m["root"].as_str().unwrap_or("");
            fresh = m["fresh"].as_u64().unwrap_or(u64::MAX);
            match graph_html::app::App::with_files(src, crate::files(), root) {
                Ok(mut a) => match a.restore(&states) {
                    Ok(_) => {
                        let v = drawn(&a);
                        app = Some(a);
                        v
                    }
                    Err(e) => json!({ "error": e.to_string() }),
                },
                Err(e) => json!({ "error": e.to_string() }),
            }
        } else if let Some(e) = request.get("event") {
            match (app.as_mut(), serde_json::from_value::<graph_html::app::Event>(e.clone())) {
                (Some(a), Ok(event)) => match a.handle(&event) {
                    Ok(_) => drawn(a),
                    Err(e) => json!({ "error": e.to_string() }),
                },
                (None, _) => json!({ "error": "no page is mounted" }),
                (_, Err(e)) => json!({ "error": format!("not an event: {e}") }),
            }
        } else {
            json!({ "error": "not a request" })
        };
        if writeln!(stdout, "{answer}").and_then(|_| stdout.flush()).is_err() || resident() > fresh {
            break;
        }
    }
    0
}

/// A session's pages that keep state.
#[derive(Default)]
pub(crate) struct Pages {
    /// By the id of the cell that shows each: the program it is drawn from (`src`), its
    /// `root`, what its components keep (`states`) and its `html` now.
    pub(crate) pages: HashMap<String, Value>,
    /// The notebook's tabs when it last ran (files the program includes by name).
    pub(crate) tabs: Value,
    /// The child the page last clicked is kept in, stopped when the session goes.
    pub(crate) proc: Option<PageProc>,
}

/// A page's child process, for one cell and one program.
pub(crate) struct PageProc {
    /// The cell, the program and the tabs it was mounted with.
    key: u64,
    child: Child,
    stdin: ChildStdin,
    answers: Receiver<String>,
}

impl Drop for PageProc {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The processor time a page's child may take in all (it is started again after).
const PAGE_CPU_SECONDS: u64 = 300;

fn key_of(cell: &str, live: &Value, tabs: &Value) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    cell.hash(&mut h);
    live["src"].as_str().unwrap_or("").hash(&mut h);
    live["root"].as_str().unwrap_or("").hash(&mut h);
    tabs.to_string().hash(&mut h);
    h.finish()
}

impl App {
    fn start_page(&self) -> Result<PageProc, String> {
        let mut cmd = std::process::Command::new(&self.worker);
        cmd.arg("--page").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        limit_page(&mut cmd, self.limits.memory.saturating_mul(2));
        let mut child = cmd.spawn().map_err(|_| "the page could not be started".to_string())?;
        let stdin = child.stdin.take().ok_or("the page could not be started")?;
        let out = child.stdout.take().ok_or("the page could not be started")?;
        let (tx, answers) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut r = std::io::BufReader::new(out);
            let mut line = Vec::new();
            loop {
                line.clear();
                // an answer is a line; one over 16 MB is cut (and then is no JSON)
                match r.by_ref().take(16 << 20).read_until(b'\n', &mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        if tx.send(String::from_utf8_lossy(&line).into_owned()).is_err() {
                            break;
                        }
                    }
                }
            }
        });
        Ok(PageProc { key: 0, child, stdin, answers })
    }

    /// One request to a page's child and its answer; `Err` when it gave none in time (it is
    /// stopped then) or is gone.
    fn ask_page(&self, p: &mut PageProc, request: &Value) -> Result<Value, String> {
        writeln!(p.stdin, "{request}").and_then(|_| p.stdin.flush()).map_err(|_| "the page has stopped".to_string())?;
        match p.answers.recv_timeout(self.limits.timeout) {
            Ok(line) => serde_json::from_str(&line).map_err(|_| "the page's answer could not be read".to_string()),
            Err(RecvTimeoutError::Timeout) => {
                let _ = p.child.kill();
                Err(format!("the page took longer than {} s and was stopped", self.limits.timeout.as_secs()))
            }
            Err(RecvTimeoutError::Disconnected) => Err("the page stopped (out of memory or time)".into()),
        }
    }

    /// `POST /api/page_event`: an event of the page a cell shows (`cell`, and the event's
    /// `target`, `name` and `value`, as `graph-patch.js` reads them). Answers the page's new
    /// `html`, or `error` (an event no component takes, an element no longer drawn: the page
    /// is as it was).
    pub(crate) fn page_event(&self, pages: &Mutex<Pages>, f: &[(String, String)]) -> Response {
        let mut pages = lock(pages);
        let pages = &mut *pages;
        let cell = get(f, "cell").unwrap_or("").to_string();
        let Some(live) = pages.pages.get(&cell).cloned() else {
            return Response::json(json!({ "error": "this cell shows no page that keeps state; run the notebook" }));
        };
        let mut event = json!({ "target": get(f, "target").unwrap_or(""), "name": get(f, "name").unwrap_or("") });
        if let Some(v) = get(f, "value") {
            event["value"] = json!(v);
        }
        let tabs = pages.tabs.clone();
        let key = key_of(&cell, &live, &tabs);
        let slot = &mut pages.proc;
        if slot.as_ref().is_some_and(|p| p.key != key) {
            *slot = None;
        }
        // a child that is gone (stopped for its memory or time) is started again from what
        // the session keeps, once
        let mut tries = 0;
        let answer = loop {
            tries += 1;
            if slot.is_none() {
                let mut p = match self.start_page() {
                    Ok(p) => p,
                    Err(e) => return Response::json(json!({ "error": e })),
                };
                let mount = json!({ "mount": {
                    "src": live["src"], "root": live["root"], "states": live["states"], "tabs": tabs,
                    "fresh": self.limits.memory / 4 * 3,
                } });
                match self.ask_page(&mut p, &mount) {
                    Ok(a) if a.get("error").is_none() => {}
                    Ok(a) => return Response::json(json!({ "error": a["error"] })),
                    Err(e) => return Response::json(json!({ "error": e })),
                }
                p.key = key;
                *slot = Some(p);
            }
            match self.ask_page(slot.as_mut().unwrap(), &json!({ "event": event })) {
                Ok(a) => break a,
                Err(e) => {
                    *slot = None;
                    if tries > 1 {
                        return Response::json(json!({ "error": e }));
                    }
                }
            }
        };
        if let Some(e) = answer.get("error") {
            return Response::json(json!({ "error": e }));
        }
        if let Some(l) = pages.pages.get_mut(&cell) {
            l["states"] = answer["states"].clone();
            l["html"] = answer["html"].clone();
        }
        Response::json(json!({ "html": answer["html"], "state": state_text(&answer["states"]) }))
    }
}

/// What the components of a page that keeps state keep (`App::states`, as JSON), written in
/// the language, one component a line: a `Reducer`'s model, a `Fields`' fields, an
/// `EventLog`'s events. The page shows it as the page's value (its Graph view).
pub(crate) fn state_text(states: &Value) -> String {
    let mut lines = Vec::new();
    for pair in states.as_array().into_iter().flatten() {
        let path = pair[0].as_str().unwrap_or("");
        let st = &pair[1];
        let text = if let Some(r) = st.get("Reducer") {
            r["model"].as_str().unwrap_or("").to_string()
        } else if let Some(f) = st.get("Fields").and_then(Value::as_object) {
            let fields: Vec<String> = f.iter().map(|(k, v)| format!("{k}: {}", v.as_str().unwrap_or(""))).collect();
            format!("{{ {} }}", fields.join(", "))
        } else if let Some(l) = st.get("Log").and_then(Value::as_array) {
            let events: Vec<&str> = l.iter().filter_map(Value::as_str).collect();
            format!("[{}]", events.join(", "))
        } else {
            continue;
        };
        lines.push(if path.is_empty() { text } else { format!("{path}: {text}") });
    }
    lines.join("\n")
}

/// The page child's limits: twice a compile's address space (it ends when its resident
/// memory passes three quarters of a compile's, and is started again), its processor time in all
/// `PAGE_CPU_SECONDS`, no core file.
#[cfg(unix)]
fn limit_page(cmd: &mut std::process::Command, memory: u64) {
    use std::os::unix::process::CommandExt;
    // SAFETY: only setrlimit runs between fork and exec, which is async-signal-safe.
    unsafe {
        cmd.pre_exec(move || {
            let set = |what, n: u64| {
                let l = libc::rlimit { rlim_cur: n as libc::rlim_t, rlim_max: n as libc::rlim_t };
                libc::setrlimit(what, &l)
            };
            set(libc::RLIMIT_AS, memory);
            set(libc::RLIMIT_CPU, PAGE_CPU_SECONDS);
            set(libc::RLIMIT_CORE, 0);
            Ok(())
        });
    }
}

#[cfg(not(unix))]
fn limit_page(_: &mut std::process::Command, _: u64) {}
