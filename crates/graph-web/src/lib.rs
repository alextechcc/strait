//! A web REPL for the language (`cargo run -p graph-web -- [address]`): one page, four tabs.
//!
//! - **REPL**: the terminal REPL of book section 13, a line at a time, as messages.
//! - **Runtime**: the structs Rust would run (section 12); give their inputs, read their
//!   outputs, see which changed, advance the kept fields.
//! - **Visualizer**: the steps left for a name (section 13), one node each, with the
//!   statement each came from.
//! - **Rust**: what `graph!` would write for the session's program.
//!
//! Everything here is testable without a socket: [`App::handle`] takes a [`Request`] and
//! gives a [`Response`]; `main.rs` only moves bytes. Each session (a cookie) keeps its own
//! statements. Each compile runs on a thread of its own with a large stack and a time limit,
//! the program's size is capped, and so is the number of sessions and of compiles running at
//! once. Nothing reads or writes files on the page's behalf.

use cargo_graph::repl::Repl;
use graph_compiler::book::externs::compile_book_with_externs;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The units case study (book section 11), loaded with "load units".
pub const UNITS: &str = include_str!("../../graph/examples/units_book/units.graph");

/// Limits on what one session or one input may cost.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// The longest a compile may take before its answer is given up.
    pub timeout: Duration,
    /// The largest program (statements typed plus what is loaded), in bytes.
    pub max_program: usize,
    /// The most sessions kept at once (the one used longest ago is forgotten first).
    pub max_sessions: usize,
    /// The most compiles running at once.
    pub max_running: usize,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            timeout: Duration::from_secs(15),
            max_program: 256 * 1024,
            max_sessions: 64,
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
        Response {
            status: 404,
            content_type: "text/plain; charset=utf-8",
            body: "not found".into(),
            set_session: None,
        }
    }
    /// The response as HTTP/1.1 bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let reason = match self.status {
            200 => "OK",
            404 => "Not Found",
            413 => "Payload Too Large",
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
/// body of `Content-Length` bytes. `None` when the bytes are not a whole request yet.
pub fn parse_request(bytes: &[u8]) -> Option<Request> {
    let text = String::from_utf8_lossy(bytes);
    let (head, rest) = text.split_once("\r\n\r\n")?;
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
    if rest.len() < len {
        return None;
    }
    Some(Request {
        method,
        path,
        query,
        body: rest[..len].to_string(),
        session,
    })
}

/// `a=1&b=x%20y` as pairs, decoded.
pub fn form(s: &str) -> Vec<(String, String)> {
    fn dec(s: &str) -> String {
        let b = s.as_bytes();
        let mut out = Vec::new();
        let mut i = 0;
        while i < b.len() {
            match b[i] {
                b'+' => out.push(b' '),
                b'%' if i + 2 < b.len() => match u8::from_str_radix(&s[i + 1..i + 3], 16) {
                    Ok(v) => {
                        out.push(v);
                        i += 2;
                    }
                    Err(_) => out.push(b'%'),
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

/// One visitor's REPL.
#[derive(Clone)]
struct Session {
    repl: Repl,
    units: bool,
    /// The outputs of the last run of each struct, to say which changed.
    last: HashMap<String, HashMap<String, String>>,
    used: Instant,
}

impl Session {
    fn new() -> Session {
        Session {
            repl: Repl::new(),
            units: false,
            last: HashMap::new(),
            used: Instant::now(),
        }
    }
}

pub struct App {
    sessions: Mutex<HashMap<String, Session>>,
    running: Arc<AtomicUsize>,
    limits: Limits,
    next_id: AtomicUsize,
}

/// Runs `f` on a thread with a large stack, giving up after the time limit. A compile that
/// runs out of time is left to finish on its own thread; its answer is not used.
fn limited<T: Send + 'static>(
    limits: &Limits,
    running: &Arc<AtomicUsize>,
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    if running.fetch_add(1, Ordering::SeqCst) >= limits.max_running {
        running.fetch_sub(1, Ordering::SeqCst);
        return Err("busy: too many programs are being compiled; try again in a moment".into());
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let r2 = running.clone();
    let spawned = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            let out = f();
            r2.fetch_sub(1, Ordering::SeqCst);
            let _ = tx.send(out);
        });
    if spawned.is_err() {
        running.fetch_sub(1, Ordering::SeqCst);
        return Err("cannot start a compile".into());
    }
    match rx.recv_timeout(limits.timeout) {
        Ok(v) => Ok(v),
        Err(_) => Err(format!(
            "this took longer than {} s, and was given up",
            limits.timeout.as_secs()
        )),
    }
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
    pub fn new(limits: Limits) -> App {
        App {
            sessions: Mutex::new(HashMap::new()),
            running: Arc::new(AtomicUsize::new(0)),
            limits,
            next_id: AtomicUsize::new(1),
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

    /// The session of a request (made when there is none), and whether it is new.
    fn session(&self, req: &Request) -> (String, Session, bool) {
        let mut ss = self.sessions.lock().unwrap();
        if let Some(id) = &req.session {
            if let Some(s) = ss.get_mut(id) {
                s.used = Instant::now();
                return (id.clone(), s.clone(), false);
            }
        }
        if ss.len() >= self.limits.max_sessions {
            if let Some(old) = ss
                .iter()
                .min_by_key(|(_, s)| s.used)
                .map(|(k, _)| k.clone())
            {
                ss.remove(&old);
            }
        }
        let id = self.new_id();
        let s = Session::new();
        ss.insert(id.clone(), s.clone());
        (id, s, true)
    }

    fn save(&self, id: &str, s: Session) {
        self.sessions.lock().unwrap().insert(id.to_string(), s);
    }

    /// Answers one request.
    pub fn handle(&self, req: &Request) -> Response {
        let (id, mut s, new) = self.session(req);
        let mut resp = match (req.method.as_str(), req.path.as_str()) {
            ("GET", "/") => Response {
                status: 200,
                content_type: "text/html; charset=utf-8",
                body: PAGE.to_string(),
                set_session: None,
            },
            ("GET", "/api/session") => {
                Response::json(json!({ "typed": s.repl.typed(), "units": s.units }))
            }
            ("POST", "/api/line") => self.line(&mut s, &form(&req.body)),
            ("POST", "/api/units") => self.units(&mut s, get(&form(&req.body), "on") == Some("1")),
            ("POST", "/api/reset") => {
                s = Session::new();
                Response::json(json!({ "ok": true }))
            }
            ("GET", "/api/runners") => self.runners(&s),
            ("POST", "/api/run") => self.run(&mut s, &form(&req.body)),
            ("GET", "/api/steps") => self.steps(&s, get(&form(&req.query), "name").unwrap_or("")),
            ("GET", "/api/rust") => self.rust(&s),
            _ => Response::not_found(),
        };
        self.save(&id, s);
        if new {
            resp.set_session = Some(id);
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
        let repl = s.repl.clone();
        match limited(&self.limits, &self.running, move || {
            let mut repl = repl;
            let out = repl.line(&line);
            (repl, out)
        }) {
            Ok((repl, out)) => {
                s.repl = repl;
                Response::json(json!({ "output": out, "typed": s.repl.typed() }))
            }
            Err(e) => {
                Response::json(json!({ "output": format!("error: {e}"), "typed": s.repl.typed() }))
            }
        }
    }

    fn units(&self, s: &mut Session, on: bool) -> Response {
        let base = if on { UNITS.to_string() } else { String::new() };
        let repl = s.repl.clone();
        match limited(&self.limits, &self.running, move || {
            let mut repl = repl;
            let r = repl.set_base(&base);
            (repl, r)
        }) {
            Ok((repl, Ok(()))) => {
                s.repl = repl;
                s.units = on;
                Response::json(json!({ "ok": true, "units": on }))
            }
            Ok((_, Err(e))) | Err(e) => Response::json(json!({ "ok": false, "error": e })),
        }
    }

    fn runners(&self, s: &Session) -> Response {
        let src = s.repl.program_text();
        match limited(&self.limits, &self.running, move || {
            match graph_compiler::book::lower::compile_str(&src) {
                Ok(c) => Ok(c.book.map(|b| b.runners).unwrap_or_default()),
                Err(d) => Err(format!("{}: {}", d.code, d.msg)),
            }
        }) {
            Ok(Ok(rs)) => {
                let list: Vec<Value> = rs
                    .iter()
                    .map(|r| {
                        json!({
                            "name": r.name,
                            "rust": r.rust_name,
                            "inputs": r.inputs.iter().map(|(p, k, kept)| json!({ "path": p.join("."), "kind": k, "kept": kept })).collect::<Vec<_>>(),
                            "outputs": r.outputs.iter().map(|p| p.join(".")).collect::<Vec<_>>(),
                        })
                    })
                    .collect();
                Response::json(json!({ "runners": list }))
            }
            Ok(Err(e)) | Err(e) => Response::json(json!({ "runners": [], "error": e })),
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
        let outs: Vec<String> = f
            .iter()
            .filter(|(k, _)| k == "out")
            .map(|(_, v)| v.clone())
            .collect();
        let kept: Vec<String> = f
            .iter()
            .filter(|(k, _)| k == "kept")
            .map(|(_, v)| v.clone())
            .collect();
        let given = if values.is_empty() {
            name.clone()
        } else {
            format!("{name} & {}", nested(&values))
        };
        let src = format!("{}\n__run: {given};\n", s.repl.program_text());
        if src.len() > self.limits.max_program {
            return Response::json(json!({ "error": "the program is too big" }));
        }
        let (outs2, kept2) = (outs.clone(), kept.clone());
        let r = limited(&self.limits, &self.running, move || {
            let p = match compile_book_with_externs(&src) {
                Ok(p) => p,
                Err(e) => return Err(format!("{}: {}", e.code, e.message)),
            };
            let read = |path: &str| match p.show(&format!("__run.{path}")) {
                Ok(v) => v,
                Err(e) if e.code == "E-NOT-KNOWN" => "(waiting for its inputs)".to_string(),
                Err(e) => format!("({}: {})", e.code, e.message),
            };
            let o: Vec<(String, String)> = outs2.iter().map(|x| (x.clone(), read(x))).collect();
            let n: Vec<(String, String)> = kept2
                .iter()
                .map(|k| (k.clone(), read(&format!("next.{k}"))))
                .collect();
            Ok((o, n))
        });
        match r {
            Ok(Ok((o, n))) => {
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
            Ok(Err(e)) | Err(e) => Response::json(json!({ "error": e })),
        }
    }

    fn steps(&self, s: &Session, name: &str) -> Response {
        let src = s.repl.program_text();
        let name = name.to_string();
        if !name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '.')
            || name.is_empty()
        {
            return Response::json(json!({ "steps": [], "error": "name a struct or a value" }));
        }
        match limited(&self.limits, &self.running, move || {
            let p = compile_book_with_externs(&src)
                .map_err(|e| format!("{}: {}", e.code, e.message))?;
            let steps = p
                .steps(&name)
                .map_err(|e| format!("{}: {}", e.code, e.message))?;
            let left = p.what_is_left(&name).unwrap_or_default();
            Ok::<_, String>((steps, left))
        }) {
            Ok(Ok((steps, left))) => {
                let list: Vec<Value> = steps
                    .iter()
                    .map(|st| json!({ "op": st.op, "text": st.text, "reads": st.reads, "line": st.line, "statement": st.statement }))
                    .collect();
                Response::json(json!({ "steps": list, "left": left }))
            }
            Ok(Err(e)) | Err(e) => Response::json(json!({ "steps": [], "error": e })),
        }
    }

    fn rust(&self, s: &Session) -> Response {
        let src = s.repl.program_text();
        match limited(&self.limits, &self.running, move || {
            cargo_graph::repl::rust_of(&src)
        }) {
            Ok(code) => Response::json(json!({ "rust": code })),
            Err(e) => Response::json(json!({ "rust": "", "error": e })),
        }
    }
}

/// The page: four tabs, inline CSS and JavaScript (works offline on a phone).
pub const PAGE: &str = include_str!("page.html");
