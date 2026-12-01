//! The editor's questions answered by the language's own tools (`tooling.graph`, DESIGN_TYPES
//! §8): where a word is defined and every place that writes or reads it (`/api/definition`,
//! and the hover card's name, kind, doc comment, sets and definition as written,
//! `/api/inspect`), what is wrong with the names of the cells (`/api/diagnostics`), the names
//! the cells define (`/api/symbols`) and what may be written at the caret
//! (`/api/complete_at`).
//!
//! **The host** (`graph_tool_host`, shared with the language server). A worker keeps one
//! program of the tools: the library, the REPL's answers (`repl_tools.graph`, the queries in
//! the page's shape) and the library's outline, read from the server's cache (`Tools::dir`:
//! the server makes it once, in a child of its own, `make_outline`). The cells are written as
//! one text (`definition::tool_text`: each cell's lines as written, each question a statement
//! of its own after them), made into a `ToolFile` once for each text: what one question works
//! out of it (its names, `file.names`) the next question about the same text finds, until an
//! edit makes another text. The files the cells include (a tab, `html.graph`, the units) are
//! read into what the text sees around it (their outline, worked out once).
//!
//! **The Rust path.** Where the tools have no answer (a field of a value the text cannot
//! name, `xs.len`, `k.room.w`) or a question goes past the evaluator's budget, the answer is
//! the compiler's (`definition::definition`), as it was before; each answer says which
//! (`answered_by`: `tooling.graph` or `compiler`, and `why` for the second).

use crate::definition::{self as dfn, Built};
use crate::notebook::Cell;
use graph_compiler::book::library::LIBRARY_FILES;
use graph_tool_host::{AskError, FileValues, ToolHost};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// The REPL's answers, in the language.
pub const REPL_TOOLS: &str = include_str!("../repl_tools.graph");

/// The path of the text the cells make.
const PATH: &str = "notebook.graph";

/// Who answered a question.
pub(crate) const BY_TOOLS: &str = "tooling.graph";
pub(crate) const BY_COMPILER: &str = "compiler";

/// The server's side: where the library's outline is kept, and whether it is being made.
pub(crate) struct Tools {
    pub(crate) dir: PathBuf,
    making: std::sync::Mutex<bool>,
}

impl Tools {
    pub(crate) fn new() -> Tools {
        Tools { dir: graph_tool_host::library_dir("GRAPH_WEB_CACHE", "graph-web"), making: std::sync::Mutex::new(false) }
    }

    /// Whether the library's outline is there for the workers to read.
    pub(crate) fn ready(&self) -> bool {
        self.dir.join("outline.graph").is_file()
    }
}

impl crate::App {
    /// Makes sure the library's outline is made: when it is not there, it is made in a child
    /// of its own (`graph-web --worker`, the `tool_outline` job: some seconds, more memory than
    /// a compile), on a thread of its own; meanwhile the questions take the Rust path.
    pub(crate) fn tools_ready(&self) -> bool {
        if self.tools.ready() {
            return true;
        }
        let mut making = crate::session::lock(&self.tools.making);
        if !*making {
            *making = true;
            let worker = self.worker.clone();
            let dir = self.tools.dir.clone();
            std::thread::spawn(move || {
                let _ = make_outline(&worker, &dir);
            });
        }
        false
    }

    /// Makes the library's outline now, waiting for it (the tests, and the server at start).
    pub fn make_tools_ready(&self) -> Result<(), String> {
        if self.tools.ready() {
            return Ok(());
        }
        let _making = crate::session::lock(&self.tools.making);
        if self.tools.ready() {
            return Ok(());
        }
        make_outline(&self.worker, &self.tools.dir)
    }
}

/// The library's outline made in a child (`tool_outline`), within 3 GiB and 5 minutes.
fn make_outline(worker: &Path, dir: &Path) -> Result<(), String> {
    use std::io::{Read, Write};
    let mut cmd = std::process::Command::new(worker);
    cmd.arg("--worker").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
    crate::session::limit_child(&mut cmd, 3 << 30, std::time::Duration::from_secs(300));
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    let job = json!({ "job": "tool_outline", "tools_dir": dir.to_string_lossy() });
    if let Some(mut w) = child.stdin.take() {
        let _ = w.write_all(job.to_string().as_bytes());
    }
    let mut out = String::new();
    if let Some(mut r) = child.stdout.take() {
        let _ = r.read_to_string(&mut out);
    }
    let _ = child.wait();
    match serde_json::from_str::<Value>(&out) {
        Ok(v) if v.get("ok").is_some() => Ok(()),
        Ok(v) => Err(v["error"].as_str().unwrap_or("the library's outline was not made").to_string()),
        Err(_) => Err("the library's outline was not made: its worker stopped".into()),
    }
}

// ------------------------------------------------------------------ the worker's side

thread_local! {
    /// The tools' program a worker keeps (`graph_tool_host`).
    static HOST: std::cell::RefCell<Option<ToolHost>> = const { std::cell::RefCell::new(None) };
}

/// Lets go of the tools' program (a worker past its memory).
pub(crate) fn forget() {
    HOST.with(|h| *h.borrow_mut() = None);
}

fn failed(message: impl Into<String>) -> AskError {
    AskError { code: "E-TOOLS".into(), message: message.into() }
}

/// The `tool_outline` job: the library's outline worked out and kept in `tools_dir`.
pub(crate) fn outline_job(job: &Value) -> Result<Value, String> {
    let dir = PathBuf::from(job["tools_dir"].as_str().unwrap_or(""));
    graph_tool_host::outline_in(&dir).map(|_| json!(true))
}

/// The cells' text made into the kept program, and `f` asked of it.
fn with_file<T>(job: &Value, built: &Built, f: impl FnOnce(&ToolHost, &FileValues) -> Result<T, AskError>) -> Result<T, AskError> {
    // (`GRAPH_WEB_TOOL_TEXT` names a file to write the text to, to ask it again by hand)
    if let Some(to) = std::env::var_os("GRAPH_WEB_TOOL_TEXT") {
        let _ = std::fs::write(to, &built.src);
    }
    HOST.with(|h| {
        let mut h = h.borrow_mut();
        if h.is_none() {
            let dir = PathBuf::from(job["tools_dir"].as_str().unwrap_or(""));
            let outline = graph_tool_host::outline_kept(&dir).ok_or_else(|| failed("the library's outline is not made yet"))?;
            *h = Some(ToolHost::new(REPL_TOOLS, outline).with_limits(100, 4));
        }
        let host = h.as_mut().unwrap();
        let v = host.file(PATH, &built.src, &|name| crate::file_text(name).map(str::to_string))?;
        f(host, &v)
    })
}

/// A position of a cell (a line from 0, a column in chars from 0) as the language writes a
/// position of the text (`None` when the cell is not in it).
fn position(built: &Built, cell: usize, line: usize, col: usize) -> Option<String> {
    let l = built.text_line(cell, line, col)?;
    Some(graph_tool_host::syntax_pos(l - 1, col))
}

/// A place of the text (`{ lo, hi }`, from 1) in a cell: the cell, its line (from 0), the
/// line it ends on, and its chars from the cell's start.
struct InCell {
    cell: usize,
    line: usize,
    last_line: usize,
    col: usize,
    from: usize,
    to: usize,
}

fn in_cell(built: &Built, cells: &[Cell], place: &Value) -> Option<InCell> {
    let n = |v: &Value| v.as_u64().unwrap_or(1).max(1) as usize - 1;
    let (lo, hi) = (&place["lo"], &place["hi"]);
    let (ci, l) = built.text_cell_line(n(&lo["line"]) + 1)?;
    let (_, last) = built.text_cell_line(n(&hi["line"]) + 1).unwrap_or((ci, l));
    let code = &cells.get(ci)?.code;
    let col = n(&lo["col"]);
    Some(InCell {
        cell: ci,
        line: l,
        last_line: last,
        col,
        from: dfn::offset_of(code, l, col),
        to: dfn::offset_of(code, last, n(&hi["col"])),
    })
}

/// Where a place of the library's files is in `LIBRARY_SOURCE` (they are joined in order).
fn library_line(path: &str, line: usize) -> Option<usize> {
    let mut before = 0;
    for (name, text) in LIBRARY_FILES {
        if name == path {
            return Some(before + line);
        }
        before += text.matches('\n').count();
    }
    None
}

/// A place of a definition as the page names it (`definition.rs`'s `places`).
fn place_json(built: &Built, cells: &[Cell], q: &Value) -> Option<Value> {
    let path = q["path"].as_str().unwrap_or("");
    let line = q["place"]["lo"]["line"].as_u64().unwrap_or(1) as usize;
    if path == PATH {
        let c = in_cell(built, cells, &q["place"])?;
        let code = &cells[c.cell].code;
        return Some(json!({
            "where": "cell", "cell": cells[c.cell].id, "index": c.cell,
            "line": c.line, "last_line": c.last_line, "col": c.col, "from": c.from,
            "to": if c.last_line == c.line { c.to } else { c.from },
            "text": code.lines().nth(c.line).unwrap_or("").trim(),
        }));
    }
    if let Some(at) = library_line(path, line) {
        let (source, from) = dfn::library_source(at);
        let of = dfn::library_statement(at).and_then(|(n, _, _)| n);
        return Some(json!({ "where": "library", "of": of, "line": at, "source": source, "source_line": from }));
    }
    let name = crate::file_name(path);
    let text = crate::file_text(path).or_else(|| crate::file_text(name)).unwrap_or("");
    let shown = text.lines().nth(line.saturating_sub(1)).unwrap_or("").trim();
    Some(json!({ "where": "loaded", "file": name, "line": line, "text": shown }))
}

/// What the word at `offset` of cell `cell` is, as `definition::definition` answers (with the
/// tools' card, `card`): `Ok(None)` where the tools find no definition there.
pub(crate) fn definition(job: &Value, base: &str, cells: &[Cell], cell: usize, offset: usize) -> Result<Option<Value>, AskError> {
    let (word, wstart, line, col) = match dfn::word_here(cells, cell, offset) {
        Ok(w) => w,
        Err(answer) => return Ok(Some(answer)),
    };
    let built = dfn::tool_text(base, cells);
    let Some(at) = position(&built, cell, line, col) else { return Ok(None) };
    let v = with_file(job, &built, |host, f| {
        host.ask(&format!("(repl_definition: {{ file, text, at: {at} }}).value"), &[("file", &f.file), ("text", &f.text)])
    })?;
    if v.is_null() {
        return Ok(None);
    }
    let def = &v["def"];
    let name = def["name"].as_str().unwrap_or(&word).to_string();
    let kind = def["kind"].as_str().unwrap_or("name").to_string();
    let places: Vec<Value> = def["places"].as_array().into_iter().flatten().filter_map(|q| place_json(&built, cells, q)).collect();
    let mut uses: Vec<(usize, usize, Value)> = Vec::new();
    for u in v["uses"].as_array().into_iter().flatten() {
        let Some(c) = in_cell(&built, cells, &u["place"]) else { continue };
        if uses.iter().any(|(ci, from, _)| *ci == c.cell && *from == c.from) {
            continue;
        }
        uses.push((c.cell, c.from, json!({
            "cell": cells[c.cell].id, "index": c.cell, "line": c.line,
            "from": c.from, "to": c.to, "defines": u["defines"],
        })));
    }
    uses.sort_by_key(|(ci, from, _)| (*ci, *from));
    let library = kind == "set" || places.iter().any(|p| p["where"] == "library");
    let of = places.iter().find_map(|p| p["of"].as_str().map(str::to_string));
    let entry = if library {
        crate::library::entry_for(&name, None).or_else(|| of.as_deref().and_then(|o| crate::library::entry_for(o, None)))
    } else {
        None
    };
    let card = &v["card"];
    Ok(Some(json!({
        "found": true,
        "uses": uses.into_iter().map(|(_, _, u)| u).collect::<Vec<_>>(),
        "doc": card["doc"],
        "name": name,
        "kind": kind,
        "here": v["here"],
        "places": places,
        "provided": null,
        "entry": entry.map(dfn::entry_json),
        "about": if kind == "set" { json!("A set that comes with the language (section 2).") } else { Value::Null },
        "at": { "from": wstart, "to": wstart + word.chars().count() },
        "card": card,
        "answered_by": BY_TOOLS,
    })))
}

/// The `definition` job: the tools' answer, else the compiler's (the Rust path).
pub(crate) fn definition_or_rust(job: &Value, base: &str, cells: &[Cell], cell: usize, offset: usize, bad: &[String]) -> Result<Value, String> {
    let why = match definition(job, base, cells, cell, offset) {
        Ok(Some(v)) => return Ok(v),
        Ok(None) => "no answer".to_string(),
        Err(e) if e.cancelled() => return Err(e.message),
        Err(e) => e.code,
    };
    let mut v = dfn::definition(base, cells, cell, offset, bad);
    v["answered_by"] = json!(BY_COMPILER);
    v["why"] = json!(why);
    Ok(v)
}

/// The `diagnostics` job: what is wrong with the names of the cells (`tool_diagnostics`), each
/// at its place in its cell, with the edits that fix it.
pub(crate) fn diagnostics(job: &Value, base: &str, cells: &[Cell]) -> Result<Value, AskError> {
    let built = dfn::tool_text(base, cells);
    let v = with_file(job, &built, |host, f| host.ask("(repl_diagnostics: { file }).value", &[("file", &f.file)]))?;
    let mut out = Vec::new();
    for d in v.as_array().into_iter().flatten() {
        let Some(c) = in_cell(&built, cells, &d["place"]) else { continue };
        let fixes: Vec<Value> = d["fixes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| {
                let p = in_cell(&built, cells, &f["place"]).filter(|p| p.cell == c.cell)?;
                let insert = f["insert"] == true;
                let text = f["text"].as_str().unwrap_or("");
                Some(json!({
                    "from": p.from, "to": if insert { p.from } else { p.to }, "text": text,
                    "title": if text.is_empty() { "remove this".to_string() } else if insert { format!("write `{text}` here") } else { format!("write `{text}`") },
                }))
            })
            .collect();
        out.push(json!({
            "cell": cells[c.cell].id, "index": c.cell, "line": c.line, "from": c.from, "to": c.to,
            "code": d["code"], "message": d["message"], "help": d["help"],
            "severity": if d["error"] == true { "error" } else { "warning" },
            "fixes": fixes,
        }));
    }
    Ok(json!({ "diagnostics": out, "answered_by": BY_TOOLS }))
}

/// The `symbols` job: the names the cells define (`tool_symbols`), each in its cell, with the
/// fields its braces write.
pub(crate) fn symbols(job: &Value, base: &str, cells: &[Cell]) -> Result<Value, AskError> {
    let built = dfn::tool_text(base, cells);
    let v = with_file(job, &built, |host, f| host.ask("(repl_symbols: { file }).value", &[("file", &f.file)]))?;
    let mut out = Vec::new();
    for y in v.as_array().into_iter().flatten() {
        let name = y["name"].as_str().unwrap_or("");
        if name.starts_with(dfn::QUESTION) {
            continue;
        }
        let Some(at) = in_cell(&built, cells, &y["at"]) else { continue };
        let whole = in_cell(&built, cells, &y["place"]);
        let fields: Vec<Value> = y["fields"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| {
                let q = f["places"].as_array()?.iter().find(|q| q["path"] == PATH)?;
                let p = in_cell(&built, cells, &q["place"])?;
                Some(json!({ "name": f["name"], "index": p.cell, "line": p.line, "from": p.from, "to": p.to }))
            })
            .collect();
        out.push(json!({
            "name": name, "set": y["tests"], "cell": cells[at.cell].id, "index": at.cell,
            "line": at.line, "last_line": whole.as_ref().map_or(at.line, |w| w.last_line),
            "from": at.from, "to": at.to, "fields": fields,
        }));
    }
    Ok(json!({ "symbols": out, "answered_by": BY_TOOLS }))
}

/// The `complete_at` job: the names that may be written at `offset` of cell `cell`
/// (`tool_completion`), and where the word they complete starts.
pub(crate) fn complete(job: &Value, base: &str, cells: &[Cell], cell: usize, offset: usize) -> Result<Value, AskError> {
    let code = cells.get(cell).map(|c| c.code.as_str()).ok_or_else(|| failed("no such cell"))?;
    let cs: Vec<char> = code.chars().collect();
    let offset = offset.min(cs.len());
    let mut start = offset;
    while start > 0 && (cs[start - 1].is_alphanumeric() || cs[start - 1] == '_') {
        start -= 1;
    }
    let head: String = cs[..offset].iter().collect();
    let line = head.matches('\n').count();
    let col = head.rsplit('\n').next().map_or(0, |l| l.chars().count());
    let built = dfn::tool_text(base, cells);
    // (the line as written: a question being typed, `kitchen.`, does not read, and is blank in
    // the text the names are read from)
    let Some(l) = built.program_line(cell, line) else {
        return Ok(json!({ "start": start, "candidates": [], "answered_by": BY_TOOLS }));
    };
    let written: String = built
        .src
        .split('\n')
        .enumerate()
        .map(|(k, x)| if k + 1 == l { code.split('\n').nth(line).unwrap_or("") } else { x })
        .collect::<Vec<_>>()
        .join("\n");
    let at = graph_tool_host::syntax_pos(l - 1, col);
    let v = with_file(job, &built, |host, f| {
        let text = host.value(&graph_compiler::book::tooling::quoted(&written), &[])?;
        host.ask(&format!("(repl_completion: {{ file, text, at: {at} }}).value"), &[("file", &f.file), ("text", &text)])
    })?;
    let candidates: Vec<Value> = v
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| !d["name"].as_str().unwrap_or("").starts_with(dfn::QUESTION))
        .map(|d| json!({ "name": d["name"], "kind": d["kind"] }))
        .collect();
    Ok(json!({ "start": start, "candidates": candidates, "answered_by": BY_TOOLS }))
}

/// An answer of a job of the tools alone: a cancel is the job's, anything else an answer that
/// says what stopped the tools.
pub(crate) fn answer(r: Result<Value, AskError>) -> Result<Value, String> {
    match r {
        Ok(v) => Ok(v),
        Err(e) if e.cancelled() => Err(e.message),
        Err(e) => Ok(json!({ "error": e.message, "code": e.code, "answered_by": BY_TOOLS })),
    }
}
