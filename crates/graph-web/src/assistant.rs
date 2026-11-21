//! The notebook assistant: a local model (llama.cpp's `llama-server`, OpenAI-style chat
//! completions with tools) asked for changes to the notebook's cells.
//!
//! The browser posts `{ conversation, cells, message }` to `/api/assistant/chat` and reads
//! back server-sent events: `status`, `thinking`, `text`, `tool_call`, `tool_result`,
//! `proposal`, `error` and, last, `done`. The model's tools only read (the cells, the book,
//! the library), run the notebook in the same sandboxed child process as every compile
//! (`App::job`, include refused), or propose: a proposal changes nothing here, it goes to
//! the browser, where the person accepts or rejects it. Nothing the model says reaches a
//! file, a shell or the network.
//!
//! What it may cost is bounded: one request of a session at a time, one at the model at a
//! time (the server answers one; the rest wait in a queue and are told their place), a
//! queue of at most `max_queue`, a few turns a client may start in ten minutes, the size
//! of what is sent, the steps of one turn, the tokens of one answer, each tool's output and
//! the prompt (old tool results are cut first, then old turns). Every wait has a deadline,
//! and Stop, or the browser going away, ends the turn and the model's answer with it.
//!
//! The key to the model server is read from the file `NEWLANG_LLM_KEY_FILE` (or
//! `--llm-key-file`) names; it is sent only to the model server, never logged or shown.

pub mod llm;
pub mod tools;

use crate::{App, Request, Response};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::net::{IpAddr, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// The panel's script and style, served at `/assistant.js` and `/assistant.css`.
pub const SCRIPT: &str = include_str!("assistant.js");
pub const STYLE: &str = include_str!("assistant.css");

/// How the assistant reaches its model, and its limits.
#[derive(Clone, Debug)]
pub struct Config {
    /// The model server, `http://host:port`.
    pub url: String,
    /// The file holding the key (read at each turn, so it may appear later).
    pub key_file: Option<PathBuf>,
    /// The model's name (the server's alias).
    pub model: String,
    /// `low`, `medium`, `high` or `xhigh`, passed to the chat template.
    pub reasoning_effort: String,
    pub timeouts: llm::Timeouts,
    /// How long to keep trying while the server loads its model (503) or is not up yet.
    pub wake_for: Duration,
    /// The most completions in one turn.
    pub max_steps: usize,
    /// The most tokens one completion may write (thinking included).
    pub max_tokens: u64,
    /// The model's window, in tokens.
    pub context: u64,
    /// The longest one turn may take in all.
    pub turn_time: Duration,
    /// The most turns waiting for the model at once.
    pub max_queue: usize,
    /// The most turns one client may start in ten minutes.
    pub turns_per_10_min: usize,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            url: "http://127.0.0.1:8091".into(),
            key_file: None,
            model: "swift-bonsai-2".into(),
            reasoning_effort: "medium".into(),
            timeouts: llm::Timeouts {
                connect: Duration::from_secs(3),
                first_token: Duration::from_secs(300),
                idle: Duration::from_secs(90),
                total: Duration::from_secs(600),
            },
            wake_for: Duration::from_secs(300),
            max_steps: 12,
            max_tokens: 8192,
            context: 32768,
            turn_time: Duration::from_secs(20 * 60),
            max_queue: 6,
            turns_per_10_min: 40,
        }
    }
}

impl Config {
    /// The defaults, changed by `NEWLANG_LLM_URL`, `NEWLANG_LLM_KEY_FILE`,
    /// `NEWLANG_LLM_MODEL` and `NEWLANG_LLM_EFFORT`, then by the flags `--llm-url`,
    /// `--llm-key-file`, `--llm-model` and `--llm-effort` (each followed by its value),
    /// which are taken out of `args`.
    pub fn from_env_and_args(args: &mut Vec<String>) -> Config {
        let mut c = Config::default();
        let env = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
        if let Some(v) = env("NEWLANG_LLM_URL") {
            c.url = v;
        }
        if let Some(v) = env("NEWLANG_LLM_KEY_FILE") {
            c.key_file = Some(v.into());
        }
        if let Some(v) = env("NEWLANG_LLM_MODEL") {
            c.model = v;
        }
        if let Some(v) = env("NEWLANG_LLM_EFFORT") {
            c.reasoning_effort = v;
        }
        let mut i = 0;
        while i < args.len() {
            let flag = args[i].clone();
            let (name, inline) = match flag.split_once('=') {
                Some((n, v)) => (n.to_string(), Some(v.to_string())),
                None => (flag.clone(), None),
            };
            if !["--llm-url", "--llm-key-file", "--llm-model", "--llm-effort"]
                .contains(&name.as_str())
            {
                i += 1;
                continue;
            }
            args.remove(i);
            let value = match inline {
                Some(v) => v,
                None if i < args.len() => args.remove(i),
                None => continue,
            };
            match name.as_str() {
                "--llm-url" => c.url = value,
                "--llm-key-file" => c.key_file = Some(value.into()),
                "--llm-model" => c.model = value,
                _ => c.reasoning_effort = value,
            }
        }
        c
    }

    fn key(&self) -> Result<String, String> {
        let Some(f) = &self.key_file else {
            return Err("no key file is set: start graph-web with NEWLANG_LLM_KEY_FILE=<the key file> (or --llm-key-file)".into());
        };
        let k = std::fs::read_to_string(f)
            .map_err(|_| "the key file named by NEWLANG_LLM_KEY_FILE cannot be read".to_string())?;
        let k = k.trim().to_string();
        if k.is_empty() || k.contains(char::is_whitespace) {
            return Err("the key file named by NEWLANG_LLM_KEY_FILE does not hold one key".into());
        }
        Ok(k)
    }
}

/// What to do to start the model.
const HOW_TO_START: &str = "start the model container: NEWLANG_LLM_KEY_FILE=<the key file> docker compose -f deploy/llm/docker-compose.yml up -d (the first start loads the model, which takes a minute or two)";

// ---------------------------------------------------------------- the browser's connection

/// Where the events go: the browser's connection. `gone` says whether the browser has
/// closed it (a turn whose browser is gone is stopped).
pub trait Conn: Write {
    fn gone(&mut self) -> bool {
        false
    }
}

impl Conn for TcpStream {
    fn gone(&mut self) -> bool {
        if self.set_nonblocking(true).is_err() {
            return true;
        }
        let mut b = [0u8; 1];
        let r = self.peek(&mut b);
        let _ = self.set_nonblocking(false);
        match r {
            Ok(0) => true,
            Ok(_) => false,
            Err(e) => e.kind() != std::io::ErrorKind::WouldBlock,
        }
    }
}

impl Conn for Vec<u8> {}

/// The events of one turn, written as they happen.
struct Events<'a> {
    out: &'a mut dyn Conn,
    broken: bool,
    last: Instant,
}

impl Events<'_> {
    fn send(&mut self, kind: &str, data: Value) {
        if self.broken {
            return;
        }
        let msg = format!("event: {kind}\ndata: {data}\n\n");
        if self
            .out
            .write_all(msg.as_bytes())
            .and_then(|_| self.out.flush())
            .is_err()
        {
            self.broken = true;
        }
        self.last = Instant::now();
    }
    /// A comment every few seconds: keeps the connection open, and finds out when it is not.
    fn ping(&mut self) {
        if self.last.elapsed() >= Duration::from_secs(3) {
            if self
                .out
                .write_all(b": ping\n\n")
                .and_then(|_| self.out.flush())
                .is_err()
            {
                self.broken = true;
            }
            self.last = Instant::now();
        }
    }
    fn status(&mut self, state: &str, text: &str, extra: Value) {
        let mut v = json!({ "state": state, "text": text });
        if let (Some(o), Some(e)) = (v.as_object_mut(), extra.as_object()) {
            o.extend(e.clone());
        }
        self.send("status", v);
    }
}

// ---------------------------------------------------------------- the queue

#[derive(Default)]
struct QueueState {
    waiting: VecDeque<u64>,
    active: Option<u64>,
    next: u64,
}

/// The model's turn, given back when dropped.
struct AtModel<'a>(&'a Assistant, u64);
impl Drop for AtModel<'_> {
    fn drop(&mut self) {
        let mut q = lock(&self.0.queue);
        if q.active == Some(self.1) {
            q.active = None;
        }
        q.waiting.retain(|t| *t != self.1);
        self.0.turn.notify_all();
    }
}

/// A session's running turn, forgotten when dropped.
struct Running<'a>(&'a Assistant, String);
impl Drop for Running<'_> {
    fn drop(&mut self) {
        lock(&self.0.runs).remove(&self.1);
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct Assistant {
    cfg: Config,
    queue: Mutex<QueueState>,
    turn: Condvar,
    /// The stop flag of each session's running turn.
    runs: Mutex<HashMap<String, Arc<AtomicBool>>>,
    /// When each client started its recent turns.
    recent: Mutex<HashMap<Option<IpAddr>, VecDeque<Instant>>>,
    /// The last look at the model server, kept a few seconds.
    probe: Mutex<Option<(Instant, Value)>>,
}

impl Assistant {
    pub fn new(cfg: Config) -> Assistant {
        Assistant {
            cfg,
            queue: Mutex::new(QueueState::default()),
            turn: Condvar::new(),
            runs: Mutex::new(HashMap::new()),
            recent: Mutex::new(HashMap::new()),
            probe: Mutex::new(None),
        }
    }

    pub fn config(&self) -> &Config {
        &self.cfg
    }

    /// Whether this request is the assistant's (`handle` answers it).
    pub fn owns(path: &str) -> bool {
        path == "/assistant.js" || path == "/assistant.css" || path.starts_with("/api/assistant/")
    }

    /// Answers one of the assistant's requests, writing the answer to `out`; a chat is
    /// streamed as it happens.
    pub fn handle(&self, app: &App, req: &Request, out: &mut dyn Conn) {
        let send = |out: &mut dyn Conn, r: Response| {
            let _ = out.write_all(&r.to_bytes());
        };
        match (req.method.as_str(), req.path.as_str()) {
            ("GET", "/assistant.js") => send(
                out,
                Response {
                    content_type: "text/javascript; charset=utf-8",
                    ..Response::plain(200, SCRIPT)
                },
            ),
            ("GET", "/assistant.css") => send(
                out,
                Response {
                    content_type: "text/css; charset=utf-8",
                    ..Response::plain(200, STYLE)
                },
            ),
            ("GET", "/api/assistant/status") => send(out, Response::json(self.status(req))),
            ("POST", "/api/assistant/stop") => {
                let flag = lock(&self.runs).get(&session_key(req)).cloned();
                if let Some(f) = &flag {
                    f.store(true, Ordering::SeqCst);
                }
                send(out, Response::json(json!({ "stopped": flag.is_some() })))
            }
            ("POST", "/api/assistant/chat") => {
                let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream; charset=utf-8\r\nCache-Control: no-store\r\nX-Accel-Buffering: no\r\nConnection: close\r\n\r\n";
                if out.write_all(head.as_bytes()).is_err() {
                    return;
                }
                let mut ev = Events {
                    out,
                    broken: false,
                    last: Instant::now(),
                };
                let end = self.chat(app, req, &mut ev);
                match end {
                    Ok(done) => ev.send("done", done),
                    Err(e) => {
                        ev.send("error", json!({ "message": e }));
                        ev.send(
                            "done",
                            json!({ "reason": "error", "text": "", "history": "" }),
                        );
                    }
                }
            }
            _ => send(out, Response::not_found()),
        }
    }

    /// The model server's state for the panel: `ready`, `sleeping`, `loading`, `offline`,
    /// `no_key` or `error`, with the queue, and a tag for this session (the browser keeps
    /// the conversation under it).
    pub fn status(&self, req: &Request) -> Value {
        let (queue, active) = {
            let q = lock(&self.queue);
            (q.waiting.len(), q.active.is_some())
        };
        let mine = lock(&self.runs).contains_key(&session_key(req));
        let mut v = {
            let mut p = lock(&self.probe);
            match &*p {
                Some((at, v)) if at.elapsed() < Duration::from_secs(3) => v.clone(),
                _ => {
                    let v = self.look();
                    *p = Some((Instant::now(), v.clone()));
                    v
                }
            }
        };
        v["queue"] = json!(queue);
        v["busy"] = json!(active);
        v["running_here"] = json!(mine);
        v["session"] = json!(session_tag(req));
        v["model"] = json!(self.cfg.model);
        v
    }

    fn look(&self) -> Value {
        let key = match self.cfg.key() {
            Ok(k) => k,
            Err(e) => return json!({ "state": "no_key", "text": e }),
        };
        let server = match llm::Server::parse(&self.cfg.url) {
            Ok(s) => s,
            Err(e) => return json!({ "state": "error", "text": e }),
        };
        match llm::get(&server, "/health", Some(&key), Duration::from_millis(1500)) {
            Ok((200, _)) => {
                let sleeping = llm::get(&server, "/props", Some(&key), Duration::from_millis(1500))
                    .ok()
                    .and_then(|(s, b)| (s == 200).then_some(b))
                    .and_then(|b| serde_json::from_str::<Value>(&b).ok())
                    .is_some_and(|p| p["is_sleeping"] == true);
                if sleeping {
                    json!({ "state": "sleeping", "text": "asleep: the first answer wakes it, which takes a minute or two" })
                } else {
                    json!({ "state": "ready", "text": "ready" })
                }
            }
            Ok((503, _)) => {
                json!({ "state": "loading", "text": "loading the model: it answers in a minute or two" })
            }
            Ok((401, _)) => json!({ "state": "error", "text": "the model server refused the key" }),
            Ok((s, b)) => {
                json!({ "state": "error", "text": format!("the model server answered {s}: {}", llm::error_message(&b)) })
            }
            Err(llm::Failure::Refused)
            | Err(llm::Failure::Connect(_))
            | Err(llm::Failure::Timeout(_)) => {
                json!({ "state": "offline", "text": format!("offline: {HOW_TO_START}") })
            }
            Err(e) => json!({ "state": "error", "text": e.plain() }),
        }
    }

    /// One turn: checks what was sent, waits for the model, then runs the loop.
    fn chat(&self, app: &App, req: &Request, ev: &mut Events) -> Result<Value, String> {
        let ask = Ask::read(&req.body, app.limits.max_program)?;
        let key = self.cfg.key()?;
        let server = llm::Server::parse(&self.cfg.url)?;
        // a few turns a client may start in ten minutes
        {
            let mut r = lock(&self.recent);
            let mine = r.entry(req.client).or_default();
            mine.retain(|t| t.elapsed() < Duration::from_secs(600));
            if mine.len() >= self.cfg.turns_per_10_min {
                return Err(
                    "too many requests from here in the last ten minutes; wait a little".into(),
                );
            }
            mine.push_back(Instant::now());
            if r.len() > 1000 {
                r.retain(|_, v| {
                    v.back()
                        .is_some_and(|t| t.elapsed() < Duration::from_secs(600))
                });
            }
        }
        // one turn of a session at a time
        let sk = session_key(req);
        let stop = Arc::new(AtomicBool::new(false));
        {
            let mut runs = lock(&self.runs);
            if runs.contains_key(&sk) {
                return Err("this notebook already has a request running: press Stop first".into());
            }
            runs.insert(sk.clone(), stop.clone());
        }
        let _running = Running(self, sk);
        let started = Instant::now();
        // the model answers one at a time
        let ticket = {
            let mut q = lock(&self.queue);
            if q.waiting.len() >= self.cfg.max_queue {
                return Err(format!(
                    "the model is busy and {} requests are waiting; try again later",
                    q.waiting.len()
                ));
            }
            q.next += 1;
            let t = q.next;
            q.waiting.push_back(t);
            t
        };
        let _at_model = AtModel(self, ticket);
        let mut said = usize::MAX;
        loop {
            let mut q = lock(&self.queue);
            if q.active.is_none() && q.waiting.front() == Some(&ticket) {
                q.waiting.pop_front();
                q.active = Some(ticket);
                break;
            }
            let place = q.waiting.iter().position(|t| *t == ticket).unwrap_or(0) + 1;
            if place != said {
                said = place;
                drop(q);
                ev.status(
                    "queued",
                    &format!("waiting for the model: {place} ahead of you in the queue"),
                    json!({ "position": place }),
                );
                continue;
            }
            let (q, _) = self
                .turn
                .wait_timeout(q, Duration::from_millis(500))
                .unwrap_or_else(|e| e.into_inner());
            drop(q);
            ev.ping();
            if stop.load(Ordering::SeqCst) || ev.broken || ev.out.gone() {
                return Err("stopped".into());
            }
        }
        let base = {
            let (_, s) = app
                .session(req, false)
                .map_err(|_| "the session is not available".to_string())?;
            let s = lock(&s);
            s.repl.base().to_string()
        };
        let mut turn = Turn {
            app,
            cfg: &self.cfg,
            server,
            key,
            base,
            cells: ask.cells,
            proposals: Vec::new(),
            stop,
            deadline: started + self.cfg.turn_time,
            chars_per_token: 3.0,
        };
        turn.run(&ask.conversation, &ask.message, ev)
    }
}

/// The session a request is of: its cookie, or its address when it has none.
fn session_key(req: &Request) -> String {
    match &req.session {
        Some(s) => format!("sid:{s}"),
        None => format!("ip:{:?}", req.client),
    }
}

/// A tag for the session that does not give its id away.
fn session_tag(req: &Request) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    session_key(req).hash(&mut h);
    format!("{:016x}", h.finish())
}

// ---------------------------------------------------------------- what the browser sent

/// One cell as the browser has it.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub id: String,
    pub code: String,
}

struct Ask {
    conversation: Vec<(String, String)>,
    cells: Vec<Cell>,
    message: String,
}

const MAX_MESSAGE: usize = 8000;
const MAX_HISTORY: usize = 40;

impl Ask {
    fn read(body: &str, max_program: usize) -> Result<Ask, String> {
        if body.len() > 768 << 10 {
            return Err("the request is too large".into());
        }
        let v: Value = serde_json::from_str(body).map_err(|_| {
            "the request is not JSON of { conversation, cells, message }".to_string()
        })?;
        let message = v["message"].as_str().unwrap_or("").trim().to_string();
        if message.is_empty() {
            return Err("write what you want changed".into());
        }
        if message.chars().count() > MAX_MESSAGE {
            return Err(format!(
                "the message is longer than {MAX_MESSAGE} characters"
            ));
        }
        let mut cells = Vec::new();
        for c in v["cells"].as_array().cloned().unwrap_or_default() {
            let (Some(id), Some(code)) = (c["id"].as_str(), c["code"].as_str()) else {
                return Err("each cell is { id, code }".into());
            };
            if id.is_empty() || id.len() > 100 || cells.iter().any(|x: &Cell| x.id == id) {
                return Err("each cell needs its own short id".into());
            }
            cells.push(Cell {
                id: id.into(),
                code: code.into(),
            });
        }
        if cells.len() > 300 {
            return Err("the notebook has more than 300 cells".into());
        }
        if cells.iter().map(|c| c.code.len()).sum::<usize>() > max_program {
            return Err(format!("the notebook is over {max_program} bytes"));
        }
        let mut conversation = Vec::new();
        for m in v["conversation"].as_array().cloned().unwrap_or_default() {
            let role = m["role"].as_str().unwrap_or("");
            let content = m["content"].as_str().unwrap_or("");
            if (role == "user" || role == "assistant") && !content.trim().is_empty() {
                conversation.push((role.to_string(), tools::cap(content, 4000)));
            }
        }
        let skip = conversation.len().saturating_sub(MAX_HISTORY);
        Ok(Ask {
            conversation: conversation.split_off(skip),
            cells,
            message,
        })
    }
}

// ---------------------------------------------------------------- one turn

/// A change proposed, not made: the browser shows it and the person accepts it or not.
#[derive(Clone, Debug)]
struct Proposal {
    pid: String,
    /// `edit`, `new` or `delete`.
    kind: &'static str,
    /// The cell changed or taken out; for a new cell, the id it has until accepted.
    cell_id: String,
    /// Where a new cell goes (empty: at the end).
    after_id: String,
    text: String,
    why: String,
}

struct Turn<'a> {
    app: &'a App,
    cfg: &'a Config,
    server: llm::Server,
    key: String,
    base: String,
    cells: Vec<Cell>,
    proposals: Vec<Proposal>,
    stop: Arc<AtomicBool>,
    deadline: Instant,
    /// Measured from what the server says a prompt took.
    chars_per_token: f64,
}

/// What a tool gave: text for the model, and whether it went wrong.
struct Outcome {
    text: String,
    ok: bool,
}

fn ok(text: impl Into<String>) -> Outcome {
    Outcome {
        text: text.into(),
        ok: true,
    }
}
fn bad(text: impl Into<String>) -> Outcome {
    Outcome {
        text: text.into(),
        ok: false,
    }
}

pub fn system_prompt() -> String {
    format!(
        r#"You are the assistant of a notebook for a new programming language. It is not Rust, Python or any language you know: never guess its syntax from them; check it in the book. The person asks for changes to the notebook's cells (or asks questions). You read the cells, look things up, try your change with run_cells, and propose it. A proposal changes nothing until the person accepts it.

How to work:
1. The notebook is in the person's message. Look up what you are unsure of: search_book and read_book_section for the language, list_library and read_library_entry for what the library gives.
2. Write the smallest change that does what was asked: keep the person's names, layout and comments, and change only the cells that must change.
3. Check it with run_cells before proposing. If a cell gives an error, fix it and run again. Never propose a change that gives an error the notebook did not have.
4. Propose it with propose_edit, propose_new_cell or propose_delete (the whole new text of a cell). Then say in two or three plain sentences what you changed and why, in the book's terms (name, set, pattern, narrow, struct, field, given, computed, match, arm, list).
5. If the request is unclear or the language cannot do it, say so instead of guessing. If it is a question, answer it from the book without proposing.

The notebook: all cells together are one program; a cell holds statements (`name: pattern;`, each ending with `;`) and may end with one expression without `;`, whose value the cell shows. Cells may come in any order and read names other cells define. A line starting with `:` is a REPL command (`:left name`).

You can only read the notebook, the book and the library, run the notebook in a sandbox, and propose changes to cells. You cannot read files, run commands or reach the network.

The language, from the book:

{basics}

Key rules from the rest of the book:
- A struct is values by name: `room: {{ w: 3, h: 4, area: w * h }};`. A field may be computed from the others; inside the braces a field's name means what that field holds. Read a field with `.`: `room.area`.
- `&` combines: `Room: {{ w: Int32, h: Int32, area: w * h }}; kitchen: Room & {{ w: 3, h: 4 }};`. There are no functions: what would be one is a struct with given fields and computed ones, used with `&`.
- There is no changing a field: copy and replace, `{{ ..point, x: 10 }}`.
- `match v {{ 0 => "zero", > 0 => "positive", _ => "negative" }}`: the arms are not tried in order and must not overlap; `_` is taken when no other arm fits. `x is P` gives a Bool.
- Walking a list: `[x * 2 for x in xs]`, keeping some: `[x for x in xs, x % 2: 0]` (section 7).
"#,
        basics = tools::book_basics()
    )
}

impl Turn<'_> {
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    fn run(
        &mut self,
        history: &[(String, String)],
        message: &str,
        ev: &mut Events,
    ) -> Result<Value, String> {
        let mut messages = vec![json!({ "role": "system", "content": system_prompt() })];
        for (role, content) in history {
            messages.push(json!({ "role": role, "content": content }));
        }
        let first = messages.len();
        messages.push(json!({ "role": "user", "content": format!("{message}\n\n{}", self.notebook_text(true)) }));
        let mut malformed = 0usize;
        let mut final_text = String::new();
        let mut reason = "answered";
        let mut step = 0;
        loop {
            if step >= self.cfg.max_steps {
                reason = "step limit";
                ev.send("error", json!({ "message": format!("stopped after {} steps without a final answer; the proposals made so far are below", self.cfg.max_steps) }));
                break;
            }
            if step + 2 == self.cfg.max_steps {
                messages.push(json!({ "role": "user", "content": "(You have one step left: propose your change now if it is ready, then answer.)" }));
            }
            step += 1;
            let max_tokens = self.fit(&mut messages, first)?;
            let c = self.complete(&messages, max_tokens, ev)?;
            let (content, mut calls) = (strip_thinking(&c.content), c.calls.clone());
            let content = if calls.is_empty() {
                let (rest, found) = calls_in_text(&content);
                calls = found;
                rest
            } else {
                content
            };
            if calls.is_empty() {
                if content.trim().is_empty() {
                    if c.finish == "length" {
                        return Err("the model ran out of room while thinking, before answering; ask again more simply".into());
                    }
                    return Err("the model gave an empty answer".into());
                }
                final_text = content;
                break;
            }
            // the calls, each read and checked; a call that is not valid is answered with
            // what is wrong, and kept as `{}` (the template reads arguments as JSON)
            let mut read: Vec<(llm::RawCall, Result<Value, String>)> = Vec::new();
            for call in calls.into_iter().take(8) {
                let args = match tools::parse_args(&call.arguments) {
                    None => Err(format!("the arguments of {} were not valid JSON ({}); call it again with a JSON object", call.name, tools::cap(&call.arguments, 200))),
                    Some(v) => tools::check(&call.name, &v).map(|_| v),
                };
                read.push((call, args));
            }
            messages.push(json!({
                "role": "assistant",
                "content": content,
                "tool_calls": read.iter().map(|(c, a)| json!({
                    "id": c.id, "type": "function",
                    "function": { "name": c.name, "arguments": a.as_ref().map_or_else(|_| "{}".to_string(), Value::to_string) }
                })).collect::<Vec<_>>(),
            }));
            if read.iter().all(|(_, a)| a.is_err()) {
                malformed += 1;
            } else {
                malformed = 0;
            }
            for (call, args) in &read {
                if self.stopped() || ev.broken {
                    return Err("stopped".into());
                }
                ev.send(
                    "tool_call",
                    json!({ "id": call.id, "name": call.name, "args": args.as_ref().ok() }),
                );
                let out = match args {
                    Ok(a) => {
                        ev.status("tool", &format!("running {}", call.name), json!({}));
                        self.tool(&call.name, a, ev)
                    }
                    Err(e) => bad(e.clone()),
                };
                let text = tools::cap(&out.text, tools::MAX_RESULT);
                ev.send("tool_result", json!({ "id": call.id, "name": call.name, "ok": out.ok, "text": tools::cap(&text, 3000) }));
                messages.push(json!({ "role": "tool", "tool_call_id": call.id, "content": text }));
            }
            if malformed >= 2 {
                return Err(
                    "the model's tool calls were not valid twice in a row; ask again".into(),
                );
            }
        }
        let history = if self.proposals.is_empty() {
            final_text.clone()
        } else {
            let list: Vec<String> = self
                .proposals
                .iter()
                .map(|p| match p.kind {
                    "edit" => format!("edit {}: {}", p.cell_id, p.why),
                    "new" if p.after_id.is_empty() => format!("new cell at the end: {}", p.why),
                    "new" => format!("new cell after {}: {}", p.after_id, p.why),
                    _ => format!("delete {}: {}", p.cell_id, p.why),
                })
                .collect();
            format!("{final_text}\n\n(proposed: {})", list.join("; "))
        };
        Ok(
            json!({ "reason": reason, "text": final_text, "history": history, "proposals": self.proposals.len(), "steps": step }),
        )
    }

    /// Keeps the prompt within the window: old tool results are cut short first, then
    /// old turns of the conversation dropped. Gives the tokens left for the answer.
    fn fit(&self, messages: &mut Vec<Value>, first: usize) -> Result<u64, String> {
        let tools_size = tools::schemas().to_string().len();
        let size = |m: &Vec<Value>| -> u64 {
            ((m.iter().map(|x| x.to_string().len()).sum::<usize>() + tools_size) as f64
                / self.chars_per_token) as u64
                + 64
        };
        let room = |m: &Vec<Value>| self.cfg.context.saturating_sub(size(m));
        let want = self.cfg.max_tokens.min(4096);
        // the results of tools before the last step
        let last_assistant = messages
            .iter()
            .rposition(|m| m["role"] == "assistant")
            .unwrap_or(0);
        let mut k = first;
        while room(messages) < want && k < last_assistant {
            if messages[k]["role"] == "tool" {
                let c = messages[k]["content"].as_str().unwrap_or("").to_string();
                if c.len() > 400 {
                    messages[k]["content"] = json!(format!(
                        "{}\n… (cut short to save room; call the tool again if you need it)",
                        tools::cap(&c, 300)
                    ));
                }
            }
            k += 1;
        }
        let mut first = first;
        while room(messages) < want && first > 1 {
            messages.remove(1);
            first -= 1;
        }
        let left = room(messages).saturating_sub(256);
        if left < 1024 {
            return Err("the conversation and the notebook are too long for the model's window: clear the conversation, or ask about fewer cells".into());
        }
        Ok(left.min(self.cfg.max_tokens))
    }

    /// One completion, streamed to the browser; tried again while the server is down or
    /// loading, within `wake_for`.
    fn complete(
        &mut self,
        messages: &[Value],
        max_tokens: u64,
        ev: &mut Events,
    ) -> Result<llm::Completion, String> {
        let request = json!({
            "model": self.cfg.model,
            "messages": messages,
            "tools": tools::schemas(),
            "tool_choice": "auto",
            "max_tokens": max_tokens,
            // the model card's settings
            "temperature": 1.0,
            "top_p": 0.95,
            "top_k": 20,
            "min_p": 0.0,
            "repeat_penalty": 1.0,
            "chat_template_kwargs": { "enable_thinking": true, "reasoning_effort": self.cfg.reasoning_effort },
        });
        let wake_until = Instant::now() + self.cfg.wake_for;
        let mut tries = 0u32;
        let mut broken_once = false;
        let ev = RefCell::new(ev);
        loop {
            if self.stopped() {
                return Err("stopped".into());
            }
            let sent = Instant::now();
            let got_any = std::cell::Cell::new(false);
            let told_slow = std::cell::Cell::new(false);
            let stop = self.stop.clone();
            let deadline = self.deadline;
            let mut tick = || {
                let mut e = ev.borrow_mut();
                e.ping();
                if !got_any.get() && !told_slow.get() && sent.elapsed() > Duration::from_secs(8) {
                    told_slow.set(true);
                    e.status("waking", "waiting for the model's first word: after a sleep it loads again, which takes a minute or two", json!({}));
                }
                !(stop.load(Ordering::SeqCst)
                    || e.broken
                    || Instant::now() >= deadline
                    || e.out.gone())
            };
            let mut on = |p: llm::Piece| {
                let mut e = ev.borrow_mut();
                if !got_any.get() {
                    got_any.set(true);
                    e.status("thinking", "the model is answering", json!({}));
                }
                match p {
                    llm::Piece::Thinking(t) => e.send("thinking", json!({ "text": t })),
                    llm::Piece::Text(t) => e.send("text", json!({ "text": t })),
                    llm::Piece::Call(n) => {
                        e.status("calling", &format!("asking for {n}"), json!({}))
                    }
                }
            };
            let r = llm::chat(
                &self.server,
                Some(&self.key),
                &request,
                self.cfg.timeouts,
                &mut tick,
                &mut on,
            );
            let wait = |secs: u64, ev: &RefCell<&mut Events>| -> bool {
                let until = Instant::now() + Duration::from_secs(secs);
                while Instant::now() < until {
                    std::thread::sleep(Duration::from_millis(200));
                    let mut e = ev.borrow_mut();
                    e.ping();
                    if self.stopped() || e.broken || e.out.gone() {
                        return false;
                    }
                }
                true
            };
            match r {
                Ok(c) => {
                    if let Some(n) = c.prompt_tokens.filter(|n| *n > 100) {
                        let chars: usize =
                            messages.iter().map(|m| m.to_string().len()).sum::<usize>()
                                + tools::schemas().to_string().len();
                        self.chars_per_token = (chars as f64 / n as f64).clamp(1.5, 5.0) * 0.95;
                    }
                    return Ok(c);
                }
                Err(llm::Failure::Cancelled) => {
                    if Instant::now() >= self.deadline {
                        return Err(format!(
                            "the request took longer than {} minutes and was given up",
                            self.cfg.turn_time.as_secs() / 60
                        ));
                    }
                    return Err("stopped".into());
                }
                Err(llm::Failure::Refused) | Err(llm::Failure::Connect(_))
                    if tries < 4 && Instant::now() < wake_until =>
                {
                    let secs = 1u64 << tries;
                    ev.borrow_mut().status(
                        "connecting",
                        &format!("the model server does not answer yet; trying again in {secs} s"),
                        json!({}),
                    );
                    tries += 1;
                    if !wait(secs, &ev) {
                        return Err("stopped".into());
                    }
                }
                Err(llm::Failure::Refused) | Err(llm::Failure::Connect(_)) => {
                    return Err(format!("the model server is offline: {HOW_TO_START}"));
                }
                Err(llm::Failure::Status(503, m)) if Instant::now() < wake_until => {
                    let secs = (2u64 << tries.min(3)).min(10);
                    ev.borrow_mut().status(
                        "waking",
                        &format!("the model is loading ({m}); trying again in {secs} s"),
                        json!({}),
                    );
                    tries += 1;
                    if !wait(secs, &ev) {
                        return Err("stopped".into());
                    }
                }
                Err(llm::Failure::Broken(_)) if !broken_once && !got_any.get() => {
                    broken_once = true;
                    if !wait(2, &ev) {
                        return Err("stopped".into());
                    }
                }
                Err(e) => return Err(e.plain()),
            }
        }
    }

    /// Does one checked call.
    fn tool(&mut self, name: &str, a: &Value, ev: &mut Events) -> Outcome {
        let s = |k: &str| a[k].as_str().unwrap_or("").to_string();
        match name {
            "read_cells" => ok(self.notebook_text(false)),
            "read_cell" => match self.find(&s("cell_id")) {
                Some(k) => {
                    let gives = self
                        .run_cells(&self.cells.clone())
                        .map(|r| r.get(&self.cells[k].id).cloned().unwrap_or_default())
                        .unwrap_or_default();
                    ok(format!(
                        "cell {} (id {}):\n{}\n{}",
                        k + 1,
                        self.cells[k].id,
                        self.cells[k].code,
                        gives_line(&gives)
                    ))
                }
                None => bad(self.no_such_cell(&s("cell_id"))),
            },
            "run_cells" => {
                let mut cells = self.cells.clone();
                let mut fresh = 0;
                for e in a["edits"].as_array().into_iter().flatten() {
                    let id = e["cell_id"].as_str().unwrap_or("");
                    match find_in(&cells, id) {
                        Some(k) => cells[k].code = e["new_text"].as_str().unwrap_or("").to_string(),
                        None => return bad(self.no_such_cell(id)),
                    }
                }
                for n in a["new_cells"].as_array().into_iter().flatten() {
                    fresh += 1;
                    let cell = Cell {
                        id: format!("try{fresh}"),
                        code: n["text"].as_str().unwrap_or("").to_string(),
                    };
                    let after = n["after_id"].as_str().unwrap_or("");
                    let at = if after.is_empty() {
                        cells.len()
                    } else {
                        find_in(&cells, after).map_or(cells.len(), |k| k + 1)
                    };
                    cells.insert(at, cell);
                }
                for d in a["deletes"].as_array().into_iter().flatten() {
                    let id = d.as_str().unwrap_or("");
                    match find_in(&cells, id) {
                        Some(k) => {
                            cells.remove(k);
                        }
                        None => return bad(self.no_such_cell(id)),
                    }
                }
                match self.run_cells(&cells) {
                    Ok(r) => ok(results_text(&cells, &r)),
                    Err(e) => bad(format!("the notebook could not be run: {e}")),
                }
            }
            "search_book" => ok(tools::search_book(&s("query"))),
            "read_book_section" => ok(tools::read_book_section(
                &s("section"),
                a["page"].as_u64().unwrap_or(1) as usize,
            )),
            "list_library" => ok(tools::list_library()),
            "read_library_entry" => ok(tools::read_library_entry(&s("name"))),
            "propose_edit" | "propose_delete" => {
                let id = s("cell_id");
                let kind = if name == "propose_edit" {
                    "edit"
                } else {
                    "delete"
                };
                // an edit of a cell proposed in this turn changes that proposal
                if let Some(p) = self
                    .proposals
                    .iter_mut()
                    .find(|p| p.kind == "new" && p.cell_id == id)
                {
                    if kind == "edit" {
                        p.text = s("new_text");
                        p.why = s("why");
                    } else {
                        let pid = p.pid.clone();
                        self.proposals.retain(|p| p.pid != pid);
                        ev.send("proposal_withdrawn", json!({ "pid": pid }));
                        return ok(format!("the new cell {id} is no longer proposed"));
                    }
                    let p = p.clone();
                    return self.proposed(p, ev);
                }
                let Some(k) = self.find(&id) else {
                    return bad(self.no_such_cell(&id));
                };
                let real = self.cells[k].id.clone();
                if kind == "edit" && s("new_text") == self.cells[k].code {
                    return bad("that is the cell's text as it is: nothing would change");
                }
                let pid = self
                    .proposals
                    .iter()
                    .find(|p| p.cell_id == real)
                    .map_or_else(
                        || format!("p{}", self.proposals.len() + 1),
                        |p| p.pid.clone(),
                    );
                let p = Proposal {
                    pid,
                    kind,
                    cell_id: real,
                    after_id: String::new(),
                    text: s("new_text"),
                    why: s("why"),
                };
                self.proposed(p, ev)
            }
            "propose_new_cell" => {
                let after = s("after_id");
                let after = if after.is_empty() {
                    String::new()
                } else if let Some(k) = self.find(&after) {
                    self.cells[k].id.clone()
                } else if self
                    .proposals
                    .iter()
                    .any(|p| p.kind == "new" && p.cell_id == after)
                {
                    after
                } else {
                    return bad(self.no_such_cell(&after));
                };
                let n = self.proposals.iter().filter(|p| p.kind == "new").count() + 1;
                let p = Proposal {
                    pid: format!("p{}", self.proposals.len() + 1),
                    kind: "new",
                    cell_id: format!("new{n}"),
                    after_id: after,
                    text: s("text"),
                    why: s("why"),
                };
                self.proposed(p, ev)
            }
            _ => bad(format!("there is no tool named {name}")),
        }
    }

    /// Records a proposal (in place of an earlier one with its id), runs the notebook with
    /// every proposal applied, and sends it to the browser with what that run gave.
    fn proposed(&mut self, p: Proposal, ev: &mut Events) -> Outcome {
        match self.proposals.iter_mut().find(|x| x.pid == p.pid) {
            Some(x) => *x = p.clone(),
            None => self.proposals.push(p.clone()),
        }
        let after = self.with_proposals();
        let before = self.run_cells(&self.cells.clone()).unwrap_or_default();
        let (check, note) = match self.run_cells(&after) {
            Ok(r) => {
                let new_errors: Vec<Value> = after
                    .iter()
                    .filter_map(|c| {
                        let x = r.get(&c.id)?;
                        let was_bad = before.get(&c.id).is_some_and(|b| b.error);
                        (x.error && !was_bad)
                            .then(|| json!({ "cell": c.id, "error": tools::cap(&x.output, 400) }))
                    })
                    .collect();
                let note = if new_errors.is_empty() {
                    "with your proposals the notebook runs, with no new errors".to_string()
                } else {
                    format!("with your proposals some cells give errors they did not before; fix them and propose again:\n{}", results_text(&after, &r))
                };
                (
                    json!({ "ok": new_errors.is_empty(), "errors": new_errors, "results": after.iter().filter_map(|c| r.get(&c.id).map(|x| json!({ "cell": c.id, "output": tools::cap(&x.output, 600), "error": x.error }))).collect::<Vec<_>>() }),
                    note,
                )
            }
            Err(e) => (
                json!({ "ok": false, "errors": [{ "cell": "", "error": e }] }),
                format!("the notebook could not be run to check it: {e}"),
            ),
        };
        let old = self
            .cells
            .iter()
            .find(|c| c.id == p.cell_id)
            .map(|c| c.code.clone());
        ev.send(
            "proposal",
            json!({ "pid": p.pid, "kind": p.kind, "cell_id": p.cell_id, "after_id": p.after_id, "text": p.text, "why": p.why, "old_text": old, "check": check }),
        );
        let what = if p.kind == "new" {
            format!(" (the new cell is {} until it is accepted)", p.cell_id)
        } else {
            String::new()
        };
        let good = check["ok"] == true;
        Outcome {
            text: format!("proposal {} recorded{what}; {note}", p.pid),
            ok: good,
        }
    }

    /// The cells with every proposal of this turn applied.
    fn with_proposals(&self) -> Vec<Cell> {
        let mut cells = self.cells.clone();
        for p in &self.proposals {
            match p.kind {
                "edit" => {
                    if let Some(c) = cells.iter_mut().find(|c| c.id == p.cell_id) {
                        c.code = p.text.clone();
                    }
                }
                "delete" => cells.retain(|c| c.id != p.cell_id),
                _ => {
                    let at = if p.after_id.is_empty() {
                        cells.len()
                    } else {
                        cells
                            .iter()
                            .position(|c| c.id == p.after_id)
                            .map_or(cells.len(), |k| k + 1)
                    };
                    cells.insert(
                        at,
                        Cell {
                            id: p.cell_id.clone(),
                            code: p.text.clone(),
                        },
                    );
                }
            }
        }
        cells
    }

    fn find(&self, id: &str) -> Option<usize> {
        find_in(&self.cells, id)
    }

    fn no_such_cell(&self, id: &str) -> String {
        let ids: Vec<&str> = self.cells.iter().map(|c| c.id.as_str()).collect();
        format!(
            "there is no cell {id:?}; the cells are {}",
            if ids.is_empty() {
                "none yet".into()
            } else {
                ids.join(", ")
            }
        )
    }

    /// Runs cells in the sandbox (the worker every compile runs in): what each gives.
    fn run_cells(&self, cells: &[Cell]) -> Result<HashMap<String, Gives>, String> {
        let job = json!({ "job": "notebook", "base": self.base, "cells": cells.iter().map(|c| json!({ "id": c.id, "code": c.code })).collect::<Vec<_>>() });
        let mut tries = 0;
        let v = loop {
            match self.app.job(job.clone()) {
                Ok(v) => break v,
                Err(e) if e.starts_with("busy") && tries < 5 && !self.stopped() => {
                    tries += 1;
                    std::thread::sleep(Duration::from_millis(400));
                }
                Err(e) => return Err(e),
            }
        };
        let mut out = HashMap::new();
        for r in v["results"].as_array().cloned().unwrap_or_default() {
            let id = r["id"].as_str().unwrap_or("").to_string();
            out.insert(
                id,
                Gives {
                    output: r["output"].as_str().unwrap_or("").to_string(),
                    error: r["error"] == true,
                    page: !r["html"].is_null() || !r["template"].is_null(),
                },
            );
        }
        Ok(out)
    }

    /// The notebook for the model: every cell with what it gives (only the first lines of
    /// each when `short` and the notebook is long).
    fn notebook_text(&self, short: bool) -> String {
        if self.cells.is_empty() {
            return "The notebook is empty (no cells yet): add cells with propose_new_cell.".into();
        }
        let gives = self.run_cells(&self.cells).unwrap_or_default();
        let total: usize = self.cells.iter().map(|c| c.code.len()).sum();
        let long = short && total > 12000;
        let mut out = format!("The notebook now ({} cells):\n", self.cells.len());
        for (k, c) in self.cells.iter().enumerate() {
            let code = if long {
                format!("{} …", c.code.lines().next().unwrap_or(""))
            } else {
                c.code.clone()
            };
            out.push_str(&format!(
                "\ncell {} (id {}):\n```\n{}\n```\n{}\n",
                k + 1,
                c.id,
                code,
                gives_line(&gives.get(&c.id).cloned().unwrap_or_default())
            ));
        }
        if long {
            out.push_str(
                "\n(Only the first line of each cell is shown: read_cell gives one whole.)",
            );
        }
        tools::cap(&out, if short { 40000 } else { tools::MAX_RESULT * 2 })
    }
}

/// What a cell gives when run.
#[derive(Clone, Debug, Default)]
struct Gives {
    output: String,
    error: bool,
    page: bool,
}

fn gives_line(g: &Gives) -> String {
    let page = if g.page { " (and shows a page)" } else { "" };
    if g.error {
        format!("gives an ERROR: {}", tools::cap(&g.output, 800))
    } else if g.output.is_empty() {
        format!("gives nothing to show (it defines names){page}")
    } else {
        format!("gives: {}{page}", tools::cap(&g.output, 800))
    }
}

fn results_text(cells: &[Cell], r: &HashMap<String, Gives>) -> String {
    let mut out = String::new();
    for (k, c) in cells.iter().enumerate() {
        let g = r.get(&c.id).cloned().unwrap_or_default();
        out.push_str(&format!(
            "cell {} (id {}): {}\n",
            k + 1,
            c.id,
            gives_line(&g)
        ));
    }
    if cells.is_empty() {
        out.push_str("(no cells)");
    }
    out
}

/// A cell by its id, or by its number (`3`, `#3`, `cell 3`) as the model may write it.
fn find_in(cells: &[Cell], id: &str) -> Option<usize> {
    let id = id.trim().trim_matches('`');
    if let Some(k) = cells.iter().position(|c| c.id == id) {
        return Some(k);
    }
    let n = id.trim_start_matches("cell").trim_start_matches('#').trim();
    n.parse::<usize>()
        .ok()
        .filter(|n| *n >= 1 && *n <= cells.len())
        .map(|n| n - 1)
}

/// `<think>…</think>` taken out of an answer (when the server did not take it out).
fn strip_thinking(s: &str) -> String {
    let mut s = s.to_string();
    while let Some(a) = s.find("<think>") {
        match s[a..].find("</think>") {
            Some(b) => s.replace_range(a..a + b + "</think>".len(), ""),
            None => s.truncate(a),
        }
    }
    if let Some(b) = s.find("</think>") {
        s = s[b + "</think>".len()..].to_string();
    }
    s.trim().to_string()
}

/// Calls written into the text as `<tool_call>{"name": …, "arguments": …}</tool_call>`
/// (when the server did not read them out): the text without them, and the calls.
fn calls_in_text(s: &str) -> (String, Vec<llm::RawCall>) {
    let mut rest = String::new();
    let mut calls = Vec::new();
    let mut s = s;
    while let Some(a) = s.find("<tool_call>") {
        rest.push_str(&s[..a]);
        let after = &s[a + "<tool_call>".len()..];
        let (inner, next) = match after.find("</tool_call>") {
            Some(b) => (&after[..b], &after[b + "</tool_call>".len()..]),
            None => (after, ""),
        };
        if let Some(v) = tools::parse_args(inner) {
            let args = match &v["arguments"] {
                Value::String(x) => x.clone(),
                Value::Null => "{}".into(),
                x => x.to_string(),
            };
            calls.push(llm::RawCall {
                id: format!("text_call_{}", calls.len()),
                name: v["name"].as_str().unwrap_or("").to_string(),
                arguments: args,
            });
        }
        s = next;
    }
    rest.push_str(s);
    (rest.trim().to_string(), calls)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thinking_and_text_calls_are_read_out_of_answers() {
        assert_eq!(strip_thinking("<think>hm</think>\nHello"), "Hello");
        assert_eq!(strip_thinking("hm</think>Hello"), "Hello");
        let (rest, calls) = calls_in_text(
            "Sure.\n<tool_call>\n{\"name\": \"read_cells\", \"arguments\": {}}\n</tool_call>",
        );
        assert_eq!(rest, "Sure.");
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].name, "read_cells");
    }

    #[test]
    fn cells_are_found_by_id_or_number() {
        let cells = vec![
            Cell {
                id: "ca".into(),
                code: "a: 1;".into(),
            },
            Cell {
                id: "cb".into(),
                code: "b: 2;".into(),
            },
        ];
        assert_eq!(find_in(&cells, "cb"), Some(1));
        assert_eq!(find_in(&cells, "cell 1"), Some(0));
        assert_eq!(find_in(&cells, "#2"), Some(1));
        assert_eq!(find_in(&cells, "3"), None);
    }

    #[test]
    fn flags_are_taken_out_of_the_arguments() {
        let mut args = vec![
            "127.0.0.1:1".to_string(),
            "--llm-url".into(),
            "http://127.0.0.1:9".into(),
            "--llm-effort=high".into(),
        ];
        let c = Config::from_env_and_args(&mut args);
        assert_eq!(args, vec!["127.0.0.1:1".to_string()]);
        assert_eq!(c.url, "http://127.0.0.1:9");
        assert_eq!(c.reasoning_effort, "high");
    }
}
