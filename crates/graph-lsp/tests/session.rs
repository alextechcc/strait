//! A scripted session with the language server: the `graph-lsp` binary started with pipes for
//! its standard input and output, and JSON-RPC messages written and read as an editor does.
//! Diagnostics with their fixes, the hover card, going to a definition (in the file and in
//! the library), references, positions counted in UTF-16 units, and a request a newer one
//! replaced answered "content modified".
//!
//! The library's outline is kept in the test's own folder (`GRAPH_LSP_CACHE`): the first run
//! works it out (some seconds), later ones read it.

use serde_json::{json, Value};
use std::io::{BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

/// How long one answer may take (the first works the library's outline out).
const WAIT: Duration = Duration::from_secs(600);

struct Client {
    child: Child,
    stdin: ChildStdin,
    got: Receiver<Value>,
    /// Messages read while waiting for another.
    kept: Vec<Value>,
}

impl Client {
    fn start() -> Client {
        let cache = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("graph-lsp-cache");
        let mut child = Command::new(env!("CARGO_BIN_EXE_graph-lsp"))
            .env("GRAPH_LSP_CACHE", &cache)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("the server starts");
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let (tx, got) = channel();
        std::thread::spawn(move || {
            let mut r = BufReader::new(stdout);
            while let Ok(Some(v)) = graph_lsp::read_message(&mut r) {
                if tx.send(v).is_err() {
                    return;
                }
            }
        });
        Client { child, stdin, got, kept: vec![] }
    }

    /// Writes the messages at once (one write: the server reads them all before it can answer
    /// the first).
    fn send(&mut self, msgs: &[Value]) {
        let mut buf = Vec::new();
        for m in msgs {
            graph_lsp::write_message(&mut buf, m).unwrap();
        }
        self.stdin.write_all(&buf).unwrap();
        self.stdin.flush().unwrap();
    }

    fn next(&mut self) -> Value {
        self.got.recv_timeout(WAIT).expect("the server answers")
    }

    /// The answer to the request `id`.
    fn answer(&mut self, id: i64) -> Value {
        if let Some(k) = self.kept.iter().position(|m| m["id"] == id && m.get("method").is_none()) {
            return self.kept.remove(k);
        }
        loop {
            let m = self.next();
            if m["id"] == id && m.get("method").is_none() {
                return m;
            }
            self.kept.push(m);
        }
    }

    /// The diagnostics published for `uri` at `version`.
    fn diagnostics(&mut self, uri: &str, version: i64) -> Vec<Value> {
        let fits = |m: &Value| m["method"] == "textDocument/publishDiagnostics" && m["params"]["uri"] == uri && m["params"]["version"] == version;
        if let Some(k) = self.kept.iter().position(fits) {
            return self.kept.remove(k)["params"]["diagnostics"].as_array().unwrap().clone();
        }
        loop {
            let m = self.next();
            if fits(&m) {
                return m["params"]["diagnostics"].as_array().unwrap().clone();
            }
            self.kept.push(m);
        }
    }
}

fn request(id: i64, method: &str, params: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
}

fn notify(method: &str, params: Value) -> Value {
    json!({ "jsonrpc": "2.0", "method": method, "params": params })
}

fn at(uri: &str, line: u64, character: u64) -> Value {
    json!({ "textDocument": { "uri": uri }, "position": { "line": line, "character": character } })
}

const URI: &str = "file:///work/room.graph";

const TEXT: &str = "/// A room.\nRoom: { w: Int32, h: Int32, area: w * h };\nk: Room: { w: 3, h: 4 };\ntotal: k.area;\nn: totl + 1;\n";

#[test]
fn a_session() {
    let mut c = Client::start();
    c.send(&[
        request(1, "initialize", json!({ "processId": null, "rootUri": null, "capabilities": {} })),
        notify("initialized", json!({})),
        notify("textDocument/didOpen", json!({ "textDocument": { "uri": URI, "languageId": "strait", "version": 1, "text": TEXT } })),
    ]);
    let init = c.answer(1);
    assert_eq!(init["result"]["capabilities"]["hoverProvider"], true, "{init}");
    assert_eq!(init["result"]["capabilities"]["positionEncoding"], "utf-16", "{init}");

    // what is wrong, with the fix as a code action
    let told = c.diagnostics(URI, 1);
    let name = told.iter().find(|d| d["code"] == "E-NAME").unwrap_or_else(|| panic!("no E-NAME in {told:?}"));
    assert_eq!(name["range"]["start"], json!({ "line": 4, "character": 3 }), "{name}");
    assert!(name["message"].as_str().unwrap().contains("did you mean `total`?"), "{name}");
    c.send(&[request(2, "textDocument/codeAction", json!({
        "textDocument": { "uri": URI }, "range": name["range"], "context": { "diagnostics": [name] },
    }))]);
    let actions = c.answer(2);
    let fix = &actions["result"][0];
    assert_eq!(fix["kind"], "quickfix", "{actions}");
    assert_eq!(fix["edit"]["changes"][URI][0]["newText"], "total", "{actions}");
    assert_eq!(fix["edit"]["changes"][URI][0]["range"]["start"], json!({ "line": 4, "character": 3 }), "{actions}");

    // the hover card of `Room`, read on line 3
    c.send(&[request(3, "textDocument/hover", at(URI, 2, 4))]);
    let hover = c.answer(3);
    let card = hover["result"]["contents"]["value"].as_str().unwrap_or_else(|| panic!("{hover}"));
    assert!(card.contains("Room: { w: Int32, h: Int32, area: w * h }"), "{card}");
    assert!(card.contains("A room."), "{card}");
    // every field of its value, flat, with what the step that narrows it last says
    assert!(card.contains("w: Int32  // Room\nh: Int32  // Room\narea: w * h  // Room"), "{card}");
    c.send(&[request(31, "textDocument/hover", at(URI, 2, 0))]);
    let k = c.answer(31);
    let k = k["result"]["contents"]["value"].as_str().unwrap_or_else(|| panic!("{k}"));
    assert!(k.contains("w: 3  // k\nh: 4  // k\narea: w * h  // Room"), "{k}");

    // going to `k`, and its references
    c.send(&[request(4, "textDocument/definition", at(URI, 3, 7))]);
    let def = c.answer(4);
    assert_eq!(def["result"][0]["uri"], URI, "{def}");
    assert_eq!(def["result"][0]["range"]["start"], json!({ "line": 2, "character": 0 }), "{def}");
    c.send(&[request(5, "textDocument/references", json!({
        "textDocument": { "uri": URI }, "position": { "line": 2, "character": 0 }, "context": { "includeDeclaration": true },
    }))]);
    let refs = c.answer(5);
    let starts: Vec<&Value> = refs["result"].as_array().unwrap_or_else(|| panic!("{refs}")).iter().map(|l| &l["range"]["start"]).collect();
    assert_eq!(starts, vec![&json!({ "line": 2, "character": 0 }), &json!({ "line": 3, "character": 7 })], "{refs}");

    // `Int32` is the library's: a file the server wrote
    c.send(&[request(6, "textDocument/definition", at(URI, 1, 12))]);
    let lib = c.answer(6);
    let uri = lib["result"][0]["uri"].as_str().unwrap_or_else(|| panic!("{lib}"));
    assert!(uri.starts_with("file://") && uri.ends_with("/prelude/numbers.graph"), "{lib}");
    let path = uri.trim_start_matches("file://");
    assert!(std::fs::read_to_string(path).is_ok_and(|t| t.contains("Int32: Int: Within")), "{path}");

    // an edit, then two hovers at once: the first is answered "content modified"; and a
    // request the client cancels
    let fixed = TEXT.replace("totl", "total").replace("area;", "area;  s: \"\u{1F642}\"; t: s;");
    c.send(&[
        notify("textDocument/didChange", json!({ "textDocument": { "uri": URI, "version": 2 }, "contentChanges": [{ "text": fixed }] })),
        request(7, "textDocument/hover", at(URI, 2, 4)),
        request(8, "textDocument/hover", at(URI, 2, 4)),
        request(9, "textDocument/definition", at(URI, 3, 7)),
        notify("$/cancelRequest", json!({ "id": 9 })),
    ]);
    let first = c.answer(7);
    assert_eq!(first["error"]["code"], -32801, "{first}");
    let second = c.answer(8);
    assert!(second["result"]["contents"]["value"].as_str().is_some(), "{second}");
    let cancelled = c.answer(9);
    assert_eq!(cancelled["error"]["code"], -32800, "{cancelled}");
    assert_eq!(c.diagnostics(URI, 2), Vec::<Value>::new());

    // positions in UTF-16 units: `t: s` after a char of two units (line 4: `total: k.area;  s: "🙂"; t: s;`)
    c.send(&[request(10, "textDocument/definition", at(URI, 3, 28))]);
    let s = c.answer(10);
    assert_eq!(s["result"][0]["range"]["start"], json!({ "line": 3, "character": 16 }), "{s}");
    c.send(&[request(11, "textDocument/references", json!({
        "textDocument": { "uri": URI }, "position": { "line": 3, "character": 16 }, "context": { "includeDeclaration": false },
    }))]);
    let reads = c.answer(11);
    assert_eq!(reads["result"][0]["range"], json!({ "start": { "line": 3, "character": 28 }, "end": { "line": 3, "character": 29 } }), "{reads}");

    // completion: the fields of `k` after `k.`, and the names beginning with `t`
    // (one at a time: a newer completion makes the older worthless)
    c.send(&[request(12, "textDocument/completion", at(URI, 3, 9))]);
    let labels = |v: &Value| -> Vec<String> {
        v["result"].as_array().unwrap_or_else(|| panic!("{v}")).iter().map(|i| i["label"].as_str().unwrap().to_string()).collect()
    };
    let fields = labels(&c.answer(12));
    assert_eq!(fields, vec!["w", "h", "area"]);
    c.send(&[request(13, "textDocument/completion", at(URI, 4, 4))]);
    let begun = labels(&c.answer(13));
    assert!(begun.contains(&"total".to_string()) && begun.contains(&"t".to_string()) && begun.iter().all(|l| l.starts_with('t')), "{begun:?}");

    // the names of the file, with their fields
    c.send(&[request(14, "textDocument/documentSymbol", json!({ "textDocument": { "uri": URI } }))]);
    let symbols = c.answer(14);
    let names: Vec<&str> = symbols["result"].as_array().unwrap_or_else(|| panic!("{symbols}")).iter().map(|y| y["name"].as_str().unwrap()).collect();
    assert_eq!(names, vec!["Room", "k", "total", "s", "t", "n"], "{symbols}");
    let room: Vec<&str> = symbols["result"][0]["children"].as_array().unwrap().iter().map(|y| y["name"].as_str().unwrap()).collect();
    assert_eq!(room, vec!["w", "h", "area"], "{symbols}");

    c.send(&[request(15, "shutdown", Value::Null), notify("exit", Value::Null)]);
    assert_eq!(c.answer(15)["result"], Value::Null);
    let status = c.child.wait().unwrap();
    assert_eq!(status.code(), Some(0));
}

/// (while working on the server) How long the answers about the file `GRAPH_LSP_FILE` take:
/// the diagnostics after it is opened, then a hover, a definition and the names of the file
/// at its first name.
#[test]
#[ignore]
fn timing() {
    let path = std::env::var("GRAPH_LSP_FILE").unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let uri = format!("file://{path}");
    let mut c = Client::start();
    c.send(&[request(1, "initialize", json!({ "capabilities": {} }))]);
    c.answer(1);
    // (a first request: the kept program is made)
    let t0 = std::time::Instant::now();
    c.send(&[request(2, "shutdown_not", json!({}))]);
    c.answer(2);
    println!("the kept program made: {:?}", t0.elapsed());
    let t0 = std::time::Instant::now();
    c.send(&[notify("textDocument/didOpen", json!({ "textDocument": { "uri": uri, "languageId": "strait", "version": 1, "text": text } }))]);
    let told = c.diagnostics(&uri, 1);
    println!("diagnostics: {} in {:?}", told.len(), t0.elapsed());
    for d in told.iter().take(5) {
        println!("    {}", d["message"]);
    }
    let first = text.lines().position(|l| l.chars().next().is_some_and(|c| c.is_alphabetic())).unwrap_or(0) as u64;
    for (id, method) in [(3, "textDocument/hover"), (4, "textDocument/definition"), (5, "textDocument/documentSymbol")] {
        let t0 = std::time::Instant::now();
        c.send(&[request(id, method, at(&uri, first, 0))]);
        let a = c.answer(id);
        println!("{method}: {:?} ({} chars)", t0.elapsed(), a.to_string().len());
    }
}
