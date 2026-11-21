//! A web REPL for the language (`cargo run -p graph-web -- [address]`): one page, four tabs.
//!
//! - **REPL**: the terminal REPL of book section 13, a line at a time, as messages; its
//!   "definitions" drawer lists the names defined and the library's (`:defs`).
//! - **Runtime**: the structs Rust would run (section 12); give their inputs, read their
//!   outputs, see which changed, advance the kept fields.
//! - **Visualizer**: the steps left for a name (section 13), one node each, with the
//!   statement each came from.
//! - **Rust**: what `graph!` would write for the session's program.
//!
//! Everything here is testable without a socket: [`App::handle`] takes a [`Request`] and
//! gives a [`Response`]; `main.rs` only moves bytes.
//!
//! What a visitor may cost is bounded:
//! - Each compile runs in a child process (this same program, `graph-web --worker`), the job
//!   piped in and the answer read out, with a memory limit and a time limit: a compile that
//!   aborts, runs out of memory or stack, or never ends kills only the child, and its slot is
//!   free again at once.
//! - `include` is refused: nothing is read from disk but the built-in units library, which
//!   is part of the program itself.
//! - The program's size is capped, and so are the compiles running at once, the sessions
//!   (in all, and for each client), and, in `main.rs`, the connections and how long one
//!   request may take to arrive.
//! - A session is made only when something is sent that changes it; its requests are
//!   answered one at a time.
//! - A request is read from bytes; nothing it holds makes the server panic.

use cargo_graph::repl::Repl;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// The units case study (book section 11), loaded with "load units".
pub const UNITS: &str = include_str!("../../graph/examples/units_book/units.graph");

/// Limits on what one session or one input may cost.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// The longest a compile may take; its process is killed then.
    pub timeout: Duration,
    /// The most memory (address space) a compile's process may take, in bytes.
    pub memory: u64,
    /// The largest program (statements typed plus what is loaded), in bytes.
    pub max_program: usize,
    /// The most sessions kept at once.
    pub max_sessions: usize,
    /// The most sessions of one client (by address); its own oldest is forgotten first.
    pub max_sessions_per_client: usize,
    /// When all sessions are taken, one unused for this long may be forgotten for a new one.
    pub idle: Duration,
    /// The most compiles running at once.
    pub max_running: usize,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            timeout: Duration::from_secs(15),
            memory: 1 << 30,
            max_program: 256 * 1024,
            max_sessions: 64,
            max_sessions_per_client: 8,
            idle: Duration::from_secs(30 * 60),
            max_running: 4,
        }
    }
}

/// One HTTP request, as much as the page uses.
#[derive(Clone, Debug, Default)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub query: String,
    pub body: String,
    /// The `sid` cookie, when the browser sent one.
    pub session: Option<String>,
    /// The address the request came from.
    pub client: Option<IpAddr>,
}

#[derive(Clone, Debug)]
pub struct Response {
    pub status: u16,
    pub content_type: &'static str,
    pub body: String,
    /// A new session id to set as the `sid` cookie.
    pub set_session: Option<String>,
}

impl Response {
    fn json(v: Value) -> Response {
        Response {
            status: 200,
            content_type: "application/json; charset=utf-8",
            body: v.to_string(),
            set_session: None,
        }
    }
    fn not_found() -> Response {
        Response::plain(404, "not found")
    }
    /// A plain-text answer.
    pub fn plain(status: u16, body: &str) -> Response {
        Response {
            status,
            content_type: "text/plain; charset=utf-8",
            body: body.into(),
            set_session: None,
        }
    }
    /// The response as HTTP/1.1 bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let reason = match self.status {
            200 => "OK",
            400 => "Bad Request",
            404 => "Not Found",
            408 => "Request Timeout",
            413 => "Payload Too Large",
            503 => "Service Unavailable",
            _ => "Error",
        };
        let mut head = format!(
            "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n",
            self.status,
            reason,
            self.content_type,
            self.body.len()
        );
        if let Some(s) = &self.set_session {
            head.push_str(&format!(
                "Set-Cookie: sid={s}; Path=/; SameSite=Strict; HttpOnly\r\n"
            ));
        }
        head.push_str("\r\n");
        let mut out = head.into_bytes();
        out.extend_from_slice(self.body.as_bytes());
        out
    }
}

/// Reads one request from the bytes of a connection: the request line, the headers, and a
/// body of `Content-Length` bytes. `None` when the bytes are not a whole request yet, or
/// are not a request (`main.rs` stops reading at its size and time limits). The body is
/// decoded as text only once it is all there.
pub fn parse_request(bytes: &[u8]) -> Option<Request> {
    let end = bytes.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&bytes[..end]);
    let rest = &bytes[end + 4..];
    let mut lines = head.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let method = first.next()?.to_string();
    let target = first.next()?.to_string();
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (target, String::new()),
    };
    let mut len = 0usize;
    let mut session = None;
    for l in lines {
        let Some((k, v)) = l.split_once(':') else {
            continue;
        };
        let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
        if k == "content-length" {
            len = v.parse().ok()?;
        } else if k == "cookie" {
            for c in v.split(';') {
                if let Some(id) = c.trim().strip_prefix("sid=") {
                    session = Some(id.to_string());
                }
            }
        }
    }
    let body = rest.get(..len)?;
    Some(Request {
        method,
        path,
        query,
        body: String::from_utf8_lossy(body).into_owned(),
        session,
        client: None,
    })
}

/// `a=1&b=x%20y` as pairs, decoded (bytes first, then text: a bad escape is kept as it is).
pub fn form(s: &str) -> Vec<(String, String)> {
    fn hex(c: u8) -> Option<u8> {
        (c as char).to_digit(16).map(|d| d as u8)
    }
    fn dec(s: &str) -> String {
        let b = s.as_bytes();
        let mut out = Vec::with_capacity(b.len());
        let mut i = 0;
        while i < b.len() {
            match b[i] {
                b'+' => out.push(b' '),
                b'%' => match (
                    b.get(i + 1).copied().and_then(hex),
                    b.get(i + 2).copied().and_then(hex),
                ) {
                    (Some(h), Some(l)) => {
                        out.push(h * 16 + l);
                        i += 2;
                    }
                    _ => out.push(b'%'),
                },
                c => out.push(c),
            }
            i += 1;
        }
        String::from_utf8_lossy(&out).into_owned()
    }
    s.split('&')
        .filter(|p| !p.is_empty())
        .map(|p| match p.split_once('=') {
            Some((k, v)) => (dec(k), dec(v)),
            None => (dec(p), String::new()),
        })
        .collect()
}

fn get<'a>(pairs: &'a [(String, String)], k: &str) -> Option<&'a str> {
    pairs.iter().find(|p| p.0 == k).map(|p| p.1.as_str())
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

// ---------------------------------------------------------------- the worker (child process)

/// The child's side: reads one job (JSON) from standard input, does it, writes
/// `{"ok": answer}` or `{"error": text}` to standard output. Run by `graph-web --worker`.
/// `include` is refused in every compile here.
pub fn worker_main() -> i32 {
    let mut input = String::new();
    if std::io::stdin().read_to_string(&mut input).is_err() {
        return 2;
    }
    let job: Value = match serde_json::from_str(&input) {
        Ok(v) => v,
        Err(_) => return 2,
    };
    // a large stack: the compiler goes deep on big programs
    let out = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || work(&job))
        .ok()
        .and_then(|h| h.join().ok());
    let answer = match out {
        Some(Ok(v)) => json!({ "ok": v }),
        Some(Err(e)) => json!({ "error": e }),
        None => json!({ "error": "the compiler stopped on this program" }),
    };
    let _ = std::io::stdout().write_all(answer.to_string().as_bytes());
    0
}

/// A session's REPL in the worker: the units library, when loaded, named as its file.
fn session_repl(base: &str, typed: Vec<String>) -> Repl {
    let mut repl = Repl::from_parts(base, typed);
    if base == UNITS {
        repl.name_loaded("units.graph");
    }
    repl
}

fn work(job: &Value) -> Result<Value, String> {
    use graph_compiler::book::externs::compile_book_with_externs_in as compile;
    use graph_compiler::book::include::Files;
    let text = |k: &str| job[k].as_str().unwrap_or("").to_string();
    let src = text("src");
    match job["job"].as_str().unwrap_or("") {
        "line" => {
            let mut repl = session_repl(&text("base"), strs(&job["typed"]));
            let output = repl.line(&text("line"));
            Ok(json!({ "output": output, "typed": repl.typed() }))
        }
        "defs" => {
            let repl = session_repl(&text("base"), strs(&job["typed"]));
            Ok(Value::Array(
                repl.defs(&text("of"))
                    .into_iter()
                    .map(|d| json!({ "group": d.group, "name": d.name, "answer": d.answer, "runs": d.runs }))
                    .collect(),
            ))
        }
        "units" => {
            let mut repl = Repl::from_parts("", strs(&job["typed"]));
            repl.set_base(&text("base"))?;
            Ok(json!(true))
        }
        "runners" => {
            let c = graph_compiler::book::lower::compile_str_in(&src, Files::Refused)
                .map_err(|d| format!("{}: {}", d.code, d.msg))?;
            let rs = c.book.map(|b| b.runners).unwrap_or_default();
            Ok(Value::Array(
                rs.iter()
                    .map(|r| {
                        json!({
                            "name": r.name,
                            "rust": r.rust_name,
                            "inputs": r.inputs.iter().map(|(p, k, kept)| json!({ "path": p.join("."), "kind": k, "kept": kept })).collect::<Vec<_>>(),
                            "outputs": r.outputs.iter().map(|p| p.join(".")).collect::<Vec<_>>(),
                        })
                    })
                    .collect(),
            ))
        }
        "run" => {
            let p =
                compile(&src, Files::Refused).map_err(|e| format!("{}: {}", e.code, e.message))?;
            let read = |path: &str| match p.show(&format!("__run.{path}")) {
                Ok(v) => v,
                Err(e) if e.code == "E-NOT-KNOWN" => "(waiting for its inputs)".to_string(),
                Err(e) => format!("({}: {})", e.code, e.message),
            };
            let o: Vec<(String, String)> = strs(&job["outs"])
                .into_iter()
                .map(|x| {
                    let v = read(&x);
                    (x, v)
                })
                .collect();
            let n: Vec<(String, String)> = strs(&job["kept"])
                .into_iter()
                .map(|k| {
                    let v = read(&format!("next.{k}"));
                    (k, v)
                })
                .collect();
            Ok(json!({ "o": o, "n": n }))
        }
        "steps" => {
            let name = text("name");
            let p =
                compile(&src, Files::Refused).map_err(|e| format!("{}: {}", e.code, e.message))?;
            let steps = p
                .steps(&name)
                .map_err(|e| format!("{}: {}", e.code, e.message))?;
            let left = p.what_is_left(&name).unwrap_or_default();
            let list: Vec<Value> = steps
                .iter()
                .map(|st| json!({ "op": st.op, "text": st.text, "reads": st.reads, "line": st.line, "statement": st.statement }))
                .collect();
            Ok(json!({ "steps": list, "left": left }))
        }
        "rust" => Ok(json!(cargo_graph::repl::rust_of(&src))),
        _ => Err("no such job".into()),
    }
}

// ---------------------------------------------------------------- sessions and the server

/// One visitor's REPL.
#[derive(Clone)]
struct Session {
    repl: Repl,
    units: bool,
    /// The outputs of the last run of each struct, to say which changed.
    last: HashMap<String, HashMap<String, String>>,
}

impl Session {
    fn new() -> Session {
        Session {
            repl: Repl::new(),
            units: false,
            last: HashMap::new(),
        }
    }
}

/// A session kept: its lock answers its requests one at a time.
struct Kept {
    session: Arc<Mutex<Session>>,
    client: Option<IpAddr>,
    used: Instant,
}

pub struct App {
    sessions: Mutex<HashMap<String, Kept>>,
    running: Arc<AtomicUsize>,
    limits: Limits,
    next_id: AtomicUsize,
    /// The program run as a worker for each compile (`<it> --worker`).
    worker: PathBuf,
}

/// A compile slot, given back when dropped (whatever happens to the compile).
struct Slot(Arc<AtomicUsize>);
impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// How a value typed into an input of this kind is written in the language.
fn literal(kind: &str, text: &str) -> String {
    let t = text.trim();
    match kind {
        "Float64" | "Float32" => {
            let suffix = if kind == "Float64" {
                "float"
            } else {
                "float32"
            };
            if t.ends_with(&format!(".{suffix}")) {
                t.to_string()
            } else if t.parse::<f64>().is_ok() {
                format!("({t}).{suffix}")
            } else {
                t.to_string()
            }
        }
        "Str" => {
            if t.starts_with('"') {
                t.to_string()
            } else {
                format!("{text:?}")
            }
        }
        _ => t.to_string(),
    }
}

/// `{ a: { b: v } }` for the given paths.
fn nested(values: &[(Vec<String>, String)]) -> String {
    let mut groups: Vec<(String, Vec<(Vec<String>, String)>)> = Vec::new();
    for (p, v) in values {
        let Some((head, tail)) = p.split_first() else {
            continue;
        };
        match groups.iter_mut().find(|g| &g.0 == head) {
            Some(g) => g.1.push((tail.to_vec(), v.clone())),
            None => groups.push((head.clone(), vec![(tail.to_vec(), v.clone())])),
        }
    }
    let parts: Vec<String> = groups
        .into_iter()
        .map(|(k, sub)| {
            if sub.len() == 1 && sub[0].0.is_empty() {
                format!("{k}: {}", sub[0].1)
            } else {
                format!("{k}: {}", nested(&sub))
            }
        })
        .collect();
    format!("{{ {} }}", parts.join(", "))
}

impl App {
    /// The app, with this program itself as the worker (`main.rs` answers `--worker`).
    pub fn new(limits: Limits) -> App {
        let worker = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("graph-web"));
        App::with_worker(limits, worker)
    }

    /// The app, with the given program as the worker.
    pub fn with_worker(limits: Limits, worker: impl Into<PathBuf>) -> App {
        App {
            sessions: Mutex::new(HashMap::new()),
            running: Arc::new(AtomicUsize::new(0)),
            limits,
            next_id: AtomicUsize::new(1),
            worker: worker.into(),
        }
    }

    /// Does one job in a child process, within the limits: at most `max_running` at once,
    /// killed after `timeout`, its memory capped.
    fn job(&self, job: Value) -> Result<Value, String> {
        if self.running.fetch_add(1, Ordering::SeqCst) >= self.limits.max_running {
            self.running.fetch_sub(1, Ordering::SeqCst);
            return Err("busy: too many programs are being compiled; try again in a moment".into());
        }
        let _slot = Slot(self.running.clone());
        let mut cmd = std::process::Command::new(&self.worker);
        cmd.arg("--worker")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null());
        limit_child(&mut cmd, self.limits.memory, self.limits.timeout);
        let mut child = cmd
            .spawn()
            .map_err(|_| "cannot start a compile".to_string())?;
        let mut stdin = child.stdin.take();
        let input = job.to_string();
        let writer = std::thread::spawn(move || {
            if let Some(w) = stdin.as_mut() {
                let _ = w.write_all(input.as_bytes());
            }
        });
        let mut stdout = child.stdout.take();
        let reader = std::thread::spawn(move || {
            let mut out = Vec::new();
            if let Some(r) = stdout.as_mut() {
                let _ = r.take(64 << 20).read_to_end(&mut out);
            }
            out
        });
        let deadline = Instant::now() + self.limits.timeout;
        let status = loop {
            match child.try_wait() {
                Ok(Some(st)) => break Some(st),
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(5))
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
            }
        };
        let _ = writer.join();
        let out = reader.join().unwrap_or_default();
        let Some(status) = status else {
            return Err(format!(
                "this took longer than {} s, and was given up",
                self.limits.timeout.as_secs()
            ));
        };
        let answer: Option<Value> = serde_json::from_slice(&out).ok();
        match answer {
            Some(v) if status.success() => {
                if let Some(e) = v.get("error").and_then(Value::as_str) {
                    Err(e.to_string())
                } else {
                    Ok(v["ok"].clone())
                }
            }
            _ => Err("the compile stopped: it ran out of memory or stack, or failed".into()),
        }
    }

    fn new_id(&self) -> String {
        let n = self.next_id.fetch_add(1, Ordering::SeqCst);
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        // not a secret (the page is for a private network): only distinct
        format!("{:x}{:x}", t ^ ((n as u128) << 64), n)
    }

    /// The session of a request. One is made only when `make` (the request changes it): a
    /// client over its own limit forgets its own oldest session; when all sessions are taken,
    /// only one unused for `idle` is forgotten, else the request is refused.
    fn session(
        &self,
        req: &Request,
        make: bool,
    ) -> Result<(Option<String>, Arc<Mutex<Session>>), Response> {
        let mut ss = lock(&self.sessions);
        if let Some(id) = &req.session {
            if let Some(k) = ss.get_mut(id) {
                k.used = Instant::now();
                return Ok((Some(id.clone()), k.session.clone()));
            }
        }
        if !make {
            return Ok((None, Arc::new(Mutex::new(Session::new()))));
        }
        let oldest = |ss: &HashMap<String, Kept>, f: &dyn Fn(&Kept) -> bool| {
            ss.iter()
                .filter(|(_, k)| f(k))
                .min_by_key(|(_, k)| k.used)
                .map(|(id, _)| id.clone())
        };
        let mine = ss.values().filter(|k| k.client == req.client).count();
        if mine >= self.limits.max_sessions_per_client {
            if let Some(id) = oldest(&ss, &|k| k.client == req.client) {
                ss.remove(&id);
            }
        }
        if ss.len() >= self.limits.max_sessions {
            let idle = self.limits.idle;
            match oldest(&ss, &|k| k.used.elapsed() >= idle) {
                Some(id) => {
                    ss.remove(&id);
                }
                None => {
                    return Err(Response::json(
                        json!({ "error": "the server has too many sessions; try again later" }),
                    ))
                }
            }
        }
        let id = self.new_id();
        let s = Arc::new(Mutex::new(Session::new()));
        ss.insert(
            id.clone(),
            Kept {
                session: s.clone(),
                client: req.client,
                used: Instant::now(),
            },
        );
        Ok((Some(id), s))
    }

    /// Answers one request.
    pub fn handle(&self, req: &Request) -> Response {
        let path = (req.method.as_str(), req.path.as_str());
        if path == ("GET", "/") {
            return Response {
                status: 200,
                content_type: "text/html; charset=utf-8",
                body: PAGE.to_string(),
                set_session: None,
            };
        }
        let changes = matches!(
            path,
            (
                "POST",
                "/api/line" | "/api/units" | "/api/reset" | "/api/run"
            )
        );
        let (id, session) = match self.session(req, changes) {
            Ok(x) => x,
            Err(r) => return r,
        };
        // one request of a session at a time
        let mut s = lock(&session);
        let mut resp = match path {
            ("GET", "/api/session") => {
                Response::json(json!({ "typed": s.repl.typed(), "units": s.units }))
            }
            ("POST", "/api/line") => self.line(&mut s, &form(&req.body)),
            ("POST", "/api/units") => self.units(&mut s, get(&form(&req.body), "on") == Some("1")),
            ("POST", "/api/reset") => {
                *s = Session::new();
                Response::json(json!({ "ok": true }))
            }
            ("GET", "/api/runners") => self.runners(&s),
            ("POST", "/api/run") => self.run(&mut s, &form(&req.body)),
            ("GET", "/api/steps") => self.steps(&s, get(&form(&req.query), "name").unwrap_or("")),
            ("GET", "/api/rust") => self.rust(&s),
            ("GET", "/api/defs") => self.defs(&s, get(&form(&req.query), "of").unwrap_or("")),
            _ => Response::not_found(),
        };
        if req.session.as_deref() != id.as_deref() {
            resp.set_session = id;
        }
        resp
    }

    fn too_big(&self, s: &Session, extra: usize) -> Option<Response> {
        if s.repl.program_text().len() + extra > self.limits.max_program {
            return Some(Response::json(
                json!({ "error": format!("the program would be over {} bytes", self.limits.max_program) }),
            ));
        }
        None
    }

    fn line(&self, s: &mut Session, f: &[(String, String)]) -> Response {
        let line = get(f, "line").unwrap_or("").to_string();
        if let Some(r) = self.too_big(s, line.len()) {
            return r;
        }
        let job =
            json!({ "job": "line", "base": s.repl.base(), "typed": s.repl.typed(), "line": line });
        match self.job(job) {
            Ok(v) => {
                s.repl = Repl::from_parts(s.repl.base(), strs(&v["typed"]));
                Response::json(json!({ "output": v["output"], "typed": s.repl.typed() }))
            }
            Err(e) => {
                Response::json(json!({ "output": format!("error: {e}"), "typed": s.repl.typed() }))
            }
        }
    }

    fn units(&self, s: &mut Session, on: bool) -> Response {
        let base = if on { UNITS } else { "" };
        match self.job(json!({ "job": "units", "base": base, "typed": s.repl.typed() })) {
            Ok(_) => {
                s.repl = Repl::from_parts(base, s.repl.typed().to_vec());
                s.units = on;
                Response::json(json!({ "ok": true, "units": on }))
            }
            Err(e) => Response::json(json!({ "ok": false, "error": e })),
        }
    }

    fn runners(&self, s: &Session) -> Response {
        match self.job(json!({ "job": "runners", "src": s.repl.program_text() })) {
            Ok(list) => Response::json(json!({ "runners": list })),
            Err(e) => Response::json(json!({ "runners": [], "error": e })),
        }
    }

    /// Runs a struct with the inputs given: the program compiled again with
    /// `__run: name & { inputs }` (section 13: running is giving more), each output read.
    fn run(&self, s: &mut Session, f: &[(String, String)]) -> Response {
        let name = get(f, "name").unwrap_or("").to_string();
        if !name.chars().all(|c| c.is_alphanumeric() || c == '_') || name.is_empty() {
            return Response::json(json!({ "error": "no such struct" }));
        }
        // inputs: `in.<path>` = text, `kind.<path>` = kind; outputs to read: `out` (several)
        let mut values = Vec::new();
        for (k, v) in f {
            if let Some(path) = k.strip_prefix("in.") {
                if v.trim().is_empty() {
                    continue;
                }
                let kind = get(f, &format!("kind.{path}")).unwrap_or("value");
                values.push((
                    path.split('.').map(|x| x.to_string()).collect::<Vec<_>>(),
                    literal(kind, v),
                ));
            }
        }
        let pick = |key: &str| -> Vec<String> {
            f.iter()
                .filter(|(k, _)| k == key)
                .map(|(_, v)| v.clone())
                .collect()
        };
        let given = if values.is_empty() {
            name.clone()
        } else {
            format!("{name} & {}", nested(&values))
        };
        let src = format!("{}\n__run: {given};\n", s.repl.program_text());
        if src.len() > self.limits.max_program {
            return Response::json(json!({ "error": "the program is too big" }));
        }
        let pairs = |v: &Value| -> Vec<(String, String)> {
            v.as_array()
                .map(|a| {
                    a.iter()
                        .map(|p| {
                            (
                                p[0].as_str().unwrap_or("").to_string(),
                                p[1].as_str().unwrap_or("").to_string(),
                            )
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        match self
            .job(json!({ "job": "run", "src": src, "outs": pick("out"), "kept": pick("kept") }))
        {
            Ok(v) => {
                let (o, n) = (pairs(&v["o"]), pairs(&v["n"]));
                let last = s.last.entry(name).or_default();
                let outputs: Vec<Value> = o
                    .iter()
                    .map(|(k, v)| {
                        let changed = last.get(k).is_some_and(|old| old != v);
                        json!({ "path": k, "value": v, "changed": changed })
                    })
                    .collect();
                for (k, v) in &o {
                    last.insert(k.clone(), v.clone());
                }
                let next: Vec<Value> = n
                    .iter()
                    .map(|(k, v)| json!({ "path": k, "value": v }))
                    .collect();
                Response::json(json!({ "outputs": outputs, "next": next }))
            }
            Err(e) => Response::json(json!({ "error": e })),
        }
    }

    fn steps(&self, s: &Session, name: &str) -> Response {
        if !name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '.')
            || name.is_empty()
        {
            return Response::json(json!({ "steps": [], "error": "name a struct or a value" }));
        }
        match self.job(json!({ "job": "steps", "src": s.repl.program_text(), "name": name })) {
            Ok(v) => Response::json(v),
            Err(e) => Response::json(json!({ "steps": [], "error": e })),
        }
    }

    /// The names `:defs` lists (`of`: a prefix, or `library` and a prefix), for the drawer.
    fn defs(&self, s: &Session, of: &str) -> Response {
        if of.len() > 200 {
            return Response::json(json!({ "defs": [], "error": "name a prefix" }));
        }
        let job =
            json!({ "job": "defs", "base": s.repl.base(), "typed": s.repl.typed(), "of": of });
        match self.job(job) {
            Ok(list) => Response::json(json!({ "defs": list })),
            Err(e) => Response::json(json!({ "defs": [], "error": e })),
        }
    }

    fn rust(&self, s: &Session) -> Response {
        match self.job(json!({ "job": "rust", "src": s.repl.program_text() })) {
            Ok(code) => Response::json(json!({ "rust": code })),
            Err(e) => Response::json(json!({ "rust": "", "error": e })),
        }
    }
}

/// The child's limits, set in it before it starts: its address space, its processor time
/// (a second over the time limit, should the kill be missed), and no core file.
#[cfg(unix)]
fn limit_child(cmd: &mut std::process::Command, memory: u64, timeout: Duration) {
    use std::os::unix::process::CommandExt;
    let cpu = timeout.as_secs() + 2;
    // SAFETY: only setrlimit runs between fork and exec, which is async-signal-safe.
    unsafe {
        cmd.pre_exec(move || {
            let set = |what, n: u64| {
                let l = libc::rlimit {
                    rlim_cur: n as libc::rlim_t,
                    rlim_max: n as libc::rlim_t,
                };
                libc::setrlimit(what, &l)
            };
            set(libc::RLIMIT_AS, memory);
            set(libc::RLIMIT_CPU, cpu);
            set(libc::RLIMIT_CORE, 0);
            Ok(())
        });
    }
}

#[cfg(not(unix))]
fn limit_child(_: &mut std::process::Command, _: u64, _: Duration) {}

/// The page: four tabs, inline CSS and JavaScript (works offline on a phone).
pub const PAGE: &str = include_str!("page.html");
