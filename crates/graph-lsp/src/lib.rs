//! The language server (`cargo graph lsp`, or the `graph-lsp` binary): the Language Server
//! Protocol over standard input and output, answered by `tooling.graph` (DESIGN_TYPES §8).
//!
//! The host is thin. It carries JSON-RPC messages, keeps each open document's text, and maps
//! positions between the editor's count (UTF-16 units of a line, from 0) and the language's
//! (`SyntaxPos`: lines and chars from 1). Everything else is in the language: what is wrong
//! in a file, the hover card, where a name is defined and read, the fixes, and the shape of
//! each answer (`lsp.graph`, in this crate, written over `tooling.graph`'s queries). A value
//! the language gives is written as JSON as it is: a struct is an object, a list an array, a
//! text a string, `None` is `null`.
//!
//! **One program kept** (`graph_tool_host`, shared with the web REPL). The library's outline
//! (`tool_outline` of each of its files, some seconds) is worked out once and kept on disk
//! beside the library's files, then read into one program with `lsp.graph`; each request is a
//! question to that program (`eval_expr`), with the document's `ToolFile` as a value it
//! already holds, so what one request worked out (the file's names, `file.names`) the next
//! one about the same text finds.
//!
//! **Cancelling.** Requests are answered one at a time, in order, by one worker thread; a
//! reader thread takes each message as it comes. An edit of a document makes every request
//! about it still waiting or running worthless, and so does a newer request of the same kind
//! about the same document: those are answered "content modified" (-32801), a running one
//! stopped at the evaluator's next step (`graph_compiler::book::cancel`, as the web REPL
//! does). `$/cancelRequest` stops one the same way, answered "request cancelled" (-32800).

use graph_compiler::book::cancel::{Cancel, CONTENT_MODIFIED};
use graph_compiler::book::library::LIBRARY_FILES;
use graph_compiler::book::tooling::quoted;
use graph_tool_host::{library_dir, outline_in, AskError, FileValues, Lines, ToolHost};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};

/// The language's side of the server: the protocol's answers over `tooling.graph`.
pub const LSP_GRAPH: &str = include_str!("../lsp.graph");

/// The protocol's error codes this server answers with.
const METHOD_NOT_FOUND: i64 = -32601;
const INTERNAL_ERROR: i64 = -32603;
const REQUEST_CANCELLED: i64 = -32800;
const CONTENT_MODIFIED_CODE: i64 = -32801;

/// After how many texts made the kept program is made again (it keeps every value it was
/// asked to work out: each version of a document is one more).
const EDITS_KEPT: usize = 200;

// ------------------------------------------------------------------ the transport

/// One message read: `None` at the end of the input.
pub fn read_message(r: &mut impl BufRead) -> std::io::Result<Option<Value>> {
    let mut len: Option<usize> = None;
    loop {
        let mut line = String::new();
        if r.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            if len.is_some() {
                break;
            }
            continue;
        }
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                len = v.trim().parse().ok();
            }
        }
    }
    let mut body = vec![0u8; len.unwrap_or(0)];
    r.read_exact(&mut body)?;
    serde_json::from_slice(&body).map(Some).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

/// One message written, with its header.
pub fn write_message(w: &mut impl Write, v: &Value) -> std::io::Result<()> {
    let body = serde_json::to_string(v)?;
    write!(w, "Content-Length: {}\r\n\r\n{body}", body.len())?;
    w.flush()
}

// ------------------------------------------------------------------ positions

/// The positions of an answer (`{ line, character }`, in chars) in the editor's units: those
/// of a location in the text of its `uri`, the others in `text`.
fn editor_positions(v: &mut Value, text: &str, texts: &dyn Fn(&str) -> Option<String>, utf16: bool) {
    if !utf16 {
        return;
    }
    match v {
        Value::Array(xs) => xs.iter_mut().for_each(|x| editor_positions(x, text, texts, utf16)),
        Value::Object(m) => {
            if m.len() == 2 {
                if let (Some(l), Some(c)) = (m.get("line").and_then(Value::as_u64), m.get("character").and_then(Value::as_u64)) {
                    let u = Lines::of(text).units_at(l as usize, c as usize, utf16);
                    m.insert("character".into(), json!(u));
                    return;
                }
            }
            let own = m.get("uri").and_then(Value::as_str).and_then(texts);
            let here = own.as_deref().unwrap_or(text);
            for (_, x) in m.iter_mut() {
                editor_positions(x, here, texts, utf16);
            }
        }
        _ => {}
    }
}

/// A file uri of a path (the chars a uri may not hold written `%XX`).
fn file_uri(path: &std::path::Path) -> String {
    let mut out = String::from("file://");
    for b in path.to_string_lossy().bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

// ------------------------------------------------------------------ the queue

/// A message to handle, with what may cancel it.
struct Job {
    msg: Value,
    cancel: Cancel,
    /// Whether the client asked it cancelled (`$/cancelRequest`), not a newer message.
    by_client: Arc<AtomicBool>,
    /// The kind and the document of a request a newer one of its kind replaces, or of the
    /// diagnostics after an edit; `None` for what nothing replaces (an edit itself).
    key: Option<(String, String)>,
}

impl Job {
    fn new(msg: Value, key: Option<(String, String)>) -> Job {
        Job { msg, cancel: Cancel::new(), by_client: Arc::new(AtomicBool::new(false)), key }
    }
    fn view(&self) -> Running {
        Running { id: self.msg.get("id").cloned(), cancel: self.cancel.clone(), by_client: self.by_client.clone(), key: self.key.clone() }
    }
}

/// What the reader sees of the job running.
struct Running {
    id: Option<Value>,
    cancel: Cancel,
    by_client: Arc<AtomicBool>,
    key: Option<(String, String)>,
}

#[derive(Default)]
struct Queue {
    jobs: VecDeque<Job>,
    running: Option<Running>,
    closed: bool,
}

struct Shared {
    queue: Mutex<Queue>,
    ready: Condvar,
}

/// The document a message is about.
fn uri_of(msg: &Value) -> Option<String> {
    msg["params"]["textDocument"]["uri"].as_str().map(str::to_string)
}

/// Takes a message in: cancels what it makes worthless, and puts what is to be done in the
/// queue.
fn take_in(shared: &Shared, msg: Value) {
    let method = msg["method"].as_str().unwrap_or("").to_string();
    let mut q = shared.queue.lock().unwrap();
    let cancel_where = |q: &mut Queue, f: &dyn Fn(&Option<(String, String)>, &Option<Value>) -> bool, by_client: bool| {
        for j in q.jobs.iter() {
            if f(&j.key, &j.msg.get("id").cloned()) {
                j.by_client.store(by_client, Ordering::Relaxed);
                j.cancel.cancel();
            }
        }
        if let Some(r) = &q.running {
            if f(&r.key, &r.id) {
                r.by_client.store(by_client, Ordering::Relaxed);
                r.cancel.cancel();
            }
        }
    };
    match method.as_str() {
        "$/cancelRequest" => {
            let id = msg["params"]["id"].clone();
            cancel_where(&mut q, &|_, i| i.as_ref() == Some(&id), true);
            return;
        }
        "textDocument/didOpen" | "textDocument/didChange" | "textDocument/didClose" => {
            let uri = uri_of(&msg).unwrap_or_default();
            cancel_where(&mut q, &|k, _| k.as_ref().is_some_and(|(_, u)| *u == uri), false);
            q.jobs.push_back(Job::new(msg, None));
            if method != "textDocument/didClose" {
                q.jobs.push_back(Job::new(json!({ "method": "lsp/diagnostics", "params": { "textDocument": { "uri": uri } } }), Some(("diagnostics".into(), uri))));
            }
        }
        _ => {
            let key = match (msg.get("id"), uri_of(&msg)) {
                (Some(_), Some(uri)) => Some((method.clone(), uri)),
                _ => None,
            };
            if let Some(k) = &key {
                cancel_where(&mut q, &|other, _| other.as_ref() == Some(k), false);
            }
            q.jobs.push_back(Job::new(msg, key));
        }
    }
    shared.ready.notify_all();
}

// ------------------------------------------------------------------ the host

/// An open document: its text and version.
struct Doc {
    text: String,
    version: Value,
}

/// The kept program and the open documents.
struct Host {
    tools: ToolHost,
    /// The library's folder as a value of the kept program, and the program it is of.
    root: Option<(u64, graph_compiler::book::data::Handle)>,
    docs: HashMap<String, Doc>,
    /// The folder the library's files are written to, and its uri (with a `/` at its end).
    dir: PathBuf,
    root_uri: String,
    utf16: bool,
    shut: bool,
}

/// What a request is answered with: a result, or an error (code, message).
type Answer = Result<Value, (i64, String)>;

impl Host {
    fn new() -> Host {
        let dir = library_dir("GRAPH_LSP_CACHE", "graph-lsp");
        let root_uri = format!("{}/", file_uri(&dir).trim_end_matches('/'));
        // (the outline is read, or worked out and kept, when the program is first made)
        Host { tools: ToolHost::new(LSP_GRAPH, String::new()).with_limits(EDITS_KEPT, 4), root: None, docs: HashMap::new(), dir, root_uri, utf16: true, shut: false }
    }

    /// The kept program, made when there is none: `lsp.graph` and the library's outline (read
    /// from the disk when it was worked out before for this library).
    fn program(&mut self) -> Result<(), String> {
        if self.tools.kept().is_none() {
            let outline = outline_in(&self.dir)?;
            self.tools = ToolHost::new(LSP_GRAPH, outline).with_limits(EDITS_KEPT, 4);
            self.tools.program().map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// The text of a document or of a library file, by its uri.
    fn text_of(&self, uri: &str) -> Option<String> {
        if let Some(d) = self.docs.get(uri) {
            return Some(d.text.clone());
        }
        let name = uri.strip_prefix(&self.root_uri)?;
        LIBRARY_FILES.iter().find(|(n, _)| *n == name).map(|(_, t)| t.to_string())
    }

    /// The values of the document `uri` in the kept program, made when they are not there
    /// (a document includes no file: the library's are its outline's).
    fn made(&mut self, uri: &str) -> Result<FileValues, AskError> {
        let text = self.docs.get(uri).map(|d| d.text.clone()).ok_or_else(|| AskError { code: "E-TOOLS".into(), message: format!("{uri} is not open") })?;
        self.tools.file(uri, &text, &|_| None)
    }

    /// The value of `expr` asked of the kept program with the document's values bound (`file`,
    /// `text`, `errors`, and `root`, the library's folder), written as JSON with the editor's
    /// positions.
    fn ask(&mut self, uri: &str, expr: &str) -> Answer {
        let m = self.made(uri).map_err(|e| answer_error(&e))?;
        let generation = self.tools.generation();
        if self.root.as_ref().is_none_or(|(g, _)| *g != generation) {
            let h = self.tools.value(&quoted(&self.root_uri), &[]).map_err(|e| answer_error(&e))?;
            self.root = Some((generation, h));
        }
        let root = self.root.as_ref().unwrap().1.clone();
        let mut v = self
            .tools
            .ask(expr, &[("file", &m.file), ("text", &m.text), ("errors", &m.errors), ("root", &root)])
            .map_err(|e| answer_error(&e))?;
        let own = self.docs.get(uri).map(|d| d.text.clone()).unwrap_or_default();
        editor_positions(&mut v, &own, &|u| self.text_of(u), self.utf16);
        Ok(v)
    }

    /// The position of a request (`params.position`) as the language counts it.
    fn position(&self, uri: &str, pos: &Value) -> String {
        let line = pos["line"].as_u64().unwrap_or(0) as usize;
        let units = pos["character"].as_u64().unwrap_or(0) as usize;
        let col = self.docs.get(uri).map_or(units, |d| Lines::of(&d.text).chars_at(line, units, self.utf16));
        graph_tool_host::syntax_pos(line, col)
    }

    /// A request answered (or `None` for a notification).
    fn handle(&mut self, msg: &Value, out: &dyn Fn(Value)) -> Option<Answer> {
        let method = msg["method"].as_str().unwrap_or("");
        let params = &msg["params"];
        let uri = uri_of(msg).unwrap_or_default();
        Some(match method {
            "initialize" => {
                let offered = params["capabilities"]["general"]["positionEncodings"].as_array().cloned().unwrap_or_default();
                self.utf16 = !offered.iter().any(|e| e == "utf-32");
                Ok(json!({
                    "capabilities": {
                        "positionEncoding": if self.utf16 { "utf-16" } else { "utf-32" },
                        "textDocumentSync": { "openClose": true, "change": 1 },
                        "hoverProvider": true,
                        "definitionProvider": true,
                        "referencesProvider": true,
                        "codeActionProvider": { "codeActionKinds": ["quickfix"] },
                        "completionProvider": { "triggerCharacters": ["."] },
                        "documentSymbolProvider": true,
                    },
                    "serverInfo": { "name": "graph-lsp", "version": env!("CARGO_PKG_VERSION") },
                }))
            }
            "shutdown" => {
                self.shut = true;
                Ok(Value::Null)
            }
            "textDocument/didOpen" => {
                let d = &params["textDocument"];
                self.docs.insert(uri, Doc { text: d["text"].as_str().unwrap_or("").into(), version: d["version"].clone() });
                return None;
            }
            "textDocument/didChange" => {
                // (whole texts: the server asks for them, `change: 1`)
                if let (Some(d), Some(t)) = (self.docs.get_mut(&uri), params["contentChanges"].as_array().and_then(|c| c.last())) {
                    d.text = t["text"].as_str().unwrap_or("").into();
                    d.version = params["textDocument"]["version"].clone();
                }
                return None;
            }
            "textDocument/didClose" => {
                self.docs.remove(&uri);
                out(json!({ "jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": { "uri": uri, "diagnostics": [] } }));
                return None;
            }
            "lsp/diagnostics" => {
                if !self.docs.contains_key(&uri) {
                    return None;
                }
                let diagnostics = match self.ask(&uri, "(lsp_diagnostics: { file, errors }).value") {
                    Ok(d) => d,
                    Err((CONTENT_MODIFIED_CODE | REQUEST_CANCELLED, _)) => return None,
                    // (what stops the tools is said where the file starts)
                    Err((_, e)) => json!([{
                        "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 0 } },
                        "severity": 3, "source": "strait", "message": format!("the tools could not read this file: {e}"),
                    }]),
                };
                let version = self.docs.get(&uri).map(|d| d.version.clone()).unwrap_or(Value::Null);
                out(json!({ "jsonrpc": "2.0", "method": "textDocument/publishDiagnostics",
                            "params": { "uri": uri, "version": version, "diagnostics": diagnostics } }));
                return None;
            }
            "textDocument/hover" => {
                let at = self.position(&uri, &params["position"]);
                self.ask(&uri, &format!("(lsp_hover: {{ file, text, at: {at} }}).value"))
            }
            "textDocument/definition" => {
                let at = self.position(&uri, &params["position"]);
                self.ask(&uri, &format!("(lsp_definition: {{ file, at: {at}, root }}).value"))
            }
            "textDocument/references" => {
                let at = self.position(&uri, &params["position"]);
                let decl = params["context"]["includeDeclaration"].as_bool().unwrap_or(false);
                self.ask(&uri, &format!("(lsp_references: {{ file, at: {at}, declarations: {decl}, root }}).value"))
            }
            "textDocument/codeAction" => {
                let lo = self.position(&uri, &params["range"]["start"]);
                let hi = self.position(&uri, &params["range"]["end"]);
                self.ask(&uri, &format!("(lsp_actions: {{ file, text, errors, lo: {lo}, hi: {hi} }}).value"))
            }
            "textDocument/completion" => {
                let at = self.position(&uri, &params["position"]);
                self.ask(&uri, &format!("(lsp_completion: {{ file, text, at: {at} }}).value"))
            }
            "textDocument/documentSymbol" => self.ask(&uri, "(lsp_symbols: { file }).value"),
            "initialized" | "exit" | "$/setTrace" | "workspace/didChangeConfiguration" => return None,
            _ if msg.get("id").is_none() => return None,
            _ => Err((METHOD_NOT_FOUND, format!("{method} is not answered by this server"))),
        })
    }

}

/// The protocol's error of a question with no answer: "content modified" for a cancelled one.
fn answer_error(e: &AskError) -> (i64, String) {
    if e.cancelled() {
        (CONTENT_MODIFIED_CODE, CONTENT_MODIFIED.into())
    } else {
        (INTERNAL_ERROR, e.message.clone())
    }
}

// ------------------------------------------------------------------ serving

/// Serves the protocol on `input` and `output` until the client says `exit` or the input
/// ends: the process's exit code (0 after `shutdown`, else 1).
pub fn serve(input: impl Read + Send + 'static, output: impl Write + Send + 'static) -> i32 {
    let shared = Arc::new(Shared { queue: Mutex::new(Queue::default()), ready: Condvar::new() });
    let out = Arc::new(Mutex::new(output));
    // the reader: each message taken in as it comes
    {
        let shared = shared.clone();
        std::thread::spawn(move || {
            let mut r = BufReader::new(input);
            loop {
                match read_message(&mut r) {
                    Ok(Some(msg)) => take_in(&shared, msg),
                    Ok(None) | Err(_) => {
                        shared.queue.lock().unwrap().closed = true;
                        shared.ready.notify_all();
                        return;
                    }
                }
            }
        });
    }
    let send = |v: Value| {
        let mut o = out.lock().unwrap();
        let _ = write_message(&mut *o, &v);
    };
    // the worker: one message at a time, in order
    let mut host = Host::new();
    loop {
        let job = {
            let mut q = shared.queue.lock().unwrap();
            loop {
                if let Some(j) = q.jobs.pop_front() {
                    q.running = Some(j.view());
                    break Some(j);
                }
                if q.closed {
                    break None;
                }
                q = shared.ready.wait(q).unwrap();
            }
        };
        let Some(job) = job else { return 1 };
        if job.msg["method"] == "exit" {
            return if host.shut { 0 } else { 1 };
        }
        // (the kept program is made outside every request's flag: a request cancelled while
        // it is made would leave none, and the next would begin it again)
        if !matches!(job.msg["method"].as_str(), Some("initialize" | "initialized" | "shutdown")) {
            if let Err(e) = host.program() {
                eprintln!("graph-lsp: {e}");
            }
        }
        let id = job.msg.get("id").cloned();
        let answer = if job.cancel.is_cancelled() {
            Some(Err((0, String::new())))
        } else {
            job.cancel.within(|| host.handle(&job.msg, &send))
        };
        // a request no longer wanted, whatever it found
        let answer = match answer {
            Some(_) if job.cancel.is_cancelled() => Some(Err(if job.by_client.load(Ordering::Relaxed) {
                (REQUEST_CANCELLED, "the client cancelled this request".to_string())
            } else {
                (CONTENT_MODIFIED_CODE, CONTENT_MODIFIED.to_string())
            })),
            a => a,
        };
        shared.queue.lock().unwrap().running = None;
        if let (Some(id), Some(a)) = (id, answer) {
            send(match a {
                Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
                Err((code, message)) => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }),
            });
        }
    }
}
