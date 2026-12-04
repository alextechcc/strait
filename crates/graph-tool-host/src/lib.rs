//! The host side of `tooling.graph` (DESIGN_TYPES §8), shared by the language server
//! (`graph_lsp`) and the web REPL (`graph_web`): what every editor's host of the language's
//! tools does, and nothing an editor's protocol shapes.
//!
//! - **One kept program** ([`ToolHost`]): the library, the host's own statements (the shape
//!   of its answers: `lsp.graph`, the REPL's `repl_tools.graph`) and the library's outline as
//!   a name, `outside_`. The outline (`tool_outline` of each of the library's files, some
//!   seconds) is worked out once and kept on disk ([`outline_in`]), in a folder named by the
//!   library's text.
//! - **A file's values in it** ([`ToolHost::file`]): its text, its statements as data (the
//!   compiler's parser, or the language's own `parse` when the compiler's refuses the text,
//!   which reads past an error), the parser's errors, and the `ToolFile` the queries are
//!   given, whose `outside` is the library's outline and the outline of each file it
//!   includes. A file is made once for each text: what a query works out of it (its names,
//!   `file.names`) the next query about the same text finds.
//! - **A query asked** ([`ToolHost::ask`]): an expression of the kept program with the file's
//!   values bound, its value written as JSON as it is (a struct an object, a list an array,
//!   a text a string, `None` `null`).
//! - **Positions** ([`Lines`]): an editor's count of a line (UTF-16 units or chars, from 0)
//!   and the language's (`SyntaxPos`: lines and chars from 1).
//!
//! Every answer is the language's; the host only carries values in and out.

use graph_compiler::book::cancel::is_cancelled;
use graph_compiler::book::data::{Handle, Look};
use graph_compiler::book::library::LIBRARY_FILES;
use graph_compiler::book::tooling::{file_outline, library_outline, quoted, statements_data};
use graph_compiler::book::BookProgram;
use graph_syntax::book as ast;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

// ------------------------------------------------------------------ the library's outline

/// A folder for what the tools keep of this library (its outline, and its files for an
/// editor to open a place in): named by the library's text (a changed library is another
/// folder), in the folder the environment variable `env` names, else in the user's cache
/// under `name`.
pub fn library_dir(env: &str, name: &str) -> PathBuf {
    let base = std::env::var_os(env)
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CACHE_HOME").map(|c| PathBuf::from(c).join(name)))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache").join(name)))
        .unwrap_or_else(|| std::env::temp_dir().join(name));
    base.join(format!("library-{:016x}", library_hash()))
}

/// A hash of the library's text: what names the folder its outline is kept in.
pub fn library_hash() -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for (n, t) in LIBRARY_FILES {
        n.hash(&mut h);
        t.hash(&mut h);
    }
    h.finish()
}

/// The library's outline kept in `dir`, if it was worked out before.
pub fn outline_kept(dir: &Path) -> Option<String> {
    std::fs::read_to_string(dir.join("outline.graph")).ok()
}

/// The library's outline kept in `dir`, worked out (some seconds) and written there, with the
/// library's files beside it, when it is not there. Written whole or not at all (another
/// process may be writing it too).
pub fn outline_in(dir: &Path) -> Result<String, String> {
    if let Some(t) = outline_kept(dir) {
        return Ok(t);
    }
    let t = library_outline().map_err(|e| format!("the library's outline: {e}"))?;
    let _ = std::fs::create_dir_all(dir);
    for (name, text) in LIBRARY_FILES {
        // (a file of the prelude is in its folder, `prelude/lists.graph`)
        let at = dir.join(name);
        if let Some(up) = at.parent() {
            let _ = std::fs::create_dir_all(up);
        }
        let _ = std::fs::write(at, text);
    }
    let part = dir.join(format!("outline.graph.{}", std::process::id()));
    if std::fs::write(&part, &t).is_ok() {
        let _ = std::fs::rename(&part, dir.join("outline.graph"));
    }
    Ok(t)
}

/// Where the outline of a file an `include` names is kept in `dir`: named by its path and text.
fn included_path(dir: &Path, path: &str, text: &str) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut h);
    text.hash(&mut h);
    dir.join(format!("included-{:016x}.graph", h.finish()))
}

/// Works out the outline of a file an `include` names (`path`, its text `text`) and keeps it
/// in `dir`, where a host made [`ToolHost::keeping`] that folder reads it instead of working it
/// out (a bundled library a page includes, `html.graph`: about a second).
pub fn keep_included(dir: &Path, path: &str, text: &str) -> Result<(), String> {
    let to = included_path(dir, path, text);
    if to.is_file() {
        return Ok(());
    }
    let t = file_outline(path, text).map_err(|e| format!("the outline of {path}: {e}"))?;
    let _ = std::fs::create_dir_all(dir);
    let part = to.with_extension(format!("part{}", std::process::id()));
    std::fs::write(&part, t).map_err(|e| e.to_string())?;
    std::fs::rename(&part, &to).map_err(|e| e.to_string())
}

// ------------------------------------------------------------------ the kept program

/// Why a question had no answer: its code (`E-CANCELLED` when a newer edit or request made it
/// worthless, `E-TOO-BIG` past the evaluator's budget, the compiler's other codes) and what
/// it says.
#[derive(Clone, Debug)]
pub struct AskError {
    pub code: String,
    pub message: String,
}

impl AskError {
    fn of(e: &graph_compiler::Error) -> AskError {
        AskError { code: e.code.to_string(), message: e.to_string() }
    }
    fn other(message: impl Into<String>) -> AskError {
        AskError { code: "E-TOOLS".into(), message: message.into() }
    }
    /// Whether a newer edit or request made the question worthless.
    pub fn cancelled(&self) -> bool {
        self.code == graph_compiler::book::cancel::CANCELLED
    }
    /// Whether the question went past the evaluator's budget.
    pub fn too_big(&self) -> bool {
        self.code == "E-TOO-BIG"
    }
}

impl std::fmt::Display for AskError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

/// A file's values in the kept program: its `ToolFile` (`file`), its text (`text`) and the
/// parser's errors (`errors`, a `[SyntaxDiagnostic; _]`).
#[derive(Clone)]
pub struct FileValues {
    pub file: Handle,
    pub text: Handle,
    pub errors: Handle,
}

/// One kept program of the language's tools, and the files made in it.
pub struct ToolHost {
    /// The host's own statements, after the library's.
    own: String,
    /// The library's outline, as the language writes it.
    outline: String,
    program: Option<BookProgram>,
    /// Made again each time the program is: a value of an older one means nothing.
    generation: u64,
    /// Files made in this program, the one asked last at the end.
    files: Vec<((String, String, Vec<(String, String)>), FileValues)>,
    /// How many files were made in this program: it is made again past `remake_after`.
    made: usize,
    remake_after: usize,
    /// How many files are kept made (`files`).
    keep: usize,
    /// The outline of each file included, by its path and text.
    included: HashMap<(String, String), Handle>,
    /// What a file sees around it, by the files it includes (none: `outside_`).
    outsides: HashMap<Vec<(String, String)>, Handle>,
    /// Where the outlines of files included are kept, when they are (`keep_included`).
    kept_dir: Option<PathBuf>,
}

impl ToolHost {
    /// A host with `own` statements after the library's (the shapes of its answers), reading
    /// files against `outline` (the library's, [`outline_in`]). The program is made when
    /// first asked.
    pub fn new(own: impl Into<String>, outline: impl Into<String>) -> ToolHost {
        ToolHost {
            own: own.into(),
            outline: outline.into(),
            program: None,
            generation: 0,
            files: Vec::new(),
            made: 0,
            remake_after: 200,
            keep: 8,
            included: HashMap::new(),
            outsides: HashMap::new(),
            kept_dir: None,
        }
    }

    /// The same host, reading the outline of a file included from `dir` when it is kept there
    /// ([`keep_included`]).
    pub fn keeping(mut self, dir: impl Into<PathBuf>) -> ToolHost {
        self.kept_dir = Some(dir.into());
        self
    }

    /// After how many files made the program is made again (it keeps every value it was
    /// asked to work out: each text made is one more), and how many files stay made.
    pub fn with_limits(mut self, remake_after: usize, keep: usize) -> ToolHost {
        self.remake_after = remake_after.max(1);
        self.keep = keep.max(1);
        self
    }

    /// The kept program, made when there is none. Made outside any request's cancel flag by
    /// a host that cancels (a request cancelled while it is made would leave none).
    pub fn program(&mut self) -> Result<&BookProgram, AskError> {
        if self.program.is_none() {
            let src = format!("{}\noutside_: [ToolEntry; _]: {};\n", self.own, self.outline);
            let p = graph_compiler::Source::text(&src)
                .evaluate()
                .map_err(|e| AskError::other(format!("the tools' program does not build: {e}")))?;
            self.generation += 1;
            self.files.clear();
            self.included.clear();
            self.outsides.clear();
            self.made = 0;
            self.program = Some(p);
        }
        Ok(self.program.as_ref().unwrap())
    }

    /// The program kept, if it is made.
    pub fn kept(&self) -> Option<&BookProgram> {
        self.program.as_ref()
    }

    /// Which program the values given out belong to: another after the program is made again.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// The values of the file `path` whose text is `text` in the kept program, made when they
    /// are not there. `files` gives the text of a file an `include` names (by the name it is
    /// written with); the outline of each file included, and of those it includes, is part of
    /// what the file sees around it. A file not found is left out (its names are unknown).
    pub fn file(&mut self, path: &str, text: &str, files: &dyn Fn(&str) -> Option<String>) -> Result<FileValues, AskError> {
        let includes = included_files(text, files);
        let key = (path.to_string(), text.to_string(), includes.clone());
        if let Some(k) = self.files.iter().position(|(k, _)| *k == key) {
            let hit = self.files.remove(k);
            let v = hit.1.clone();
            self.files.push(hit);
            return Ok(v);
        }
        if self.made >= self.remake_after {
            self.program = None;
        }
        self.program()?;
        let outside = self.outside(&includes)?;
        let p = self.program.as_ref().unwrap();
        let err = |e: graph_compiler::Error| AskError::of(&e);
        let text_h = p.eval_expr(&quoted(text), &[]).map_err(err)?;
        let path_h = p.eval_expr(&quoted(path), &[]).map_err(err)?;
        let (statements, errors) = statements_data(text, path).map_err(AskError::other)?;
        let (file, errors) = if statements == "[]" && errors != "[]" {
            // the compiler's parser stops at the first error: the language's own reads past it
            let read = p.eval_expr("(parse: { text: t, path: p })", &[("t", &text_h), ("p", &path_h)]).map_err(err)?;
            (
                p.eval_expr("ToolFile: { path: p, statements: r.statements, outside: o }", &[("p", &path_h), ("r", &read), ("o", &outside)]).map_err(err)?,
                p.eval_expr("r.errors", &[("r", &read)]).map_err(err)?,
            )
        } else {
            (
                p.eval_expr(&format!("ToolFile: {{ path: p, statements: {statements}, outside: o }}"), &[("p", &path_h), ("o", &outside)]).map_err(err)?,
                p.eval_expr(&errors, &[]).map_err(err)?,
            )
        };
        let v = FileValues { file, text: text_h, errors };
        self.made += 1;
        self.files.push((key, v.clone()));
        while self.files.len() > self.keep {
            self.files.remove(0);
        }
        Ok(v)
    }

    /// The values of the file `path` whose text is `text` when they are made already (as
    /// [`ToolHost::file`] made them), without making them: a host that answers otherwise
    /// until they are (an editor's question just after an edit) asks this.
    pub fn made_file(&mut self, path: &str, text: &str, files: &dyn Fn(&str) -> Option<String>) -> Option<FileValues> {
        let key = (path.to_string(), text.to_string(), included_files(text, files));
        let k = self.files.iter().position(|(k, _)| *k == key)?;
        let hit = self.files.remove(k);
        let v = hit.1.clone();
        self.files.push(hit);
        Some(v)
    }

    /// The values of the file of `path` made last, whatever its text.
    pub fn last_file(&self, path: &str) -> Option<FileValues> {
        self.files.iter().rev().find(|((p, _, _), _)| p == path).map(|(_, v)| v.clone())
    }

    /// What a file that includes `includes` sees around it: the library's outline and theirs.
    fn outside(&mut self, includes: &[(String, String)]) -> Result<Handle, AskError> {
        if let Some(h) = self.outsides.get(includes) {
            return Ok(h.clone());
        }
        let p = self.program.as_ref().unwrap();
        let err = |e: graph_compiler::Error| AskError::of(&e);
        let mut parts = Vec::new();
        for (path, text) in includes {
            let k = (path.clone(), text.clone());
            let h = match self.included.get(&k) {
                Some(h) => h.clone(),
                None => {
                    let kept = self.kept_dir.as_ref().and_then(|d| std::fs::read_to_string(included_path(d, path, text)).ok());
                    let h = match kept {
                        Some(t) => p.eval_expr(&format!("[ToolEntry; _]: {t}"), &[]).map_err(err)?,
                        None => {
                            let (statements, _) = statements_data(text, path).map_err(AskError::other)?;
                            p.eval_expr(&format!("(tool_outline: {{ path: p, statements: {statements}, around: [] }}).value"), &[("p", &p.eval_expr(&quoted(path), &[]).map_err(err)?)])
                                .map_err(err)?
                        }
                    };
                    self.included.insert(k, h.clone());
                    h
                }
            };
            parts.push(h);
        }
        let h = if parts.is_empty() {
            p.eval_expr("outside_", &[]).map_err(err)?
        } else {
            let names: Vec<String> = (0..parts.len()).map(|k| format!("i{k}_")).collect();
            let bound: Vec<(&str, &Handle)> = names.iter().map(String::as_str).zip(parts.iter()).collect();
            let spread: String = names.iter().map(|n| format!(", ..{n}")).collect();
            p.eval_expr(&format!("[..outside_{spread}]"), &bound).map_err(err)?
        };
        self.outsides.insert(includes.to_vec(), h.clone());
        Ok(h)
    }

    /// The value of `expr` in the kept program, with `bound` names standing for values made
    /// in it, as JSON.
    pub fn ask(&self, expr: &str, bound: &[(&str, &Handle)]) -> Result<Value, AskError> {
        let p = self.program.as_ref().ok_or_else(|| AskError::other("the tools' program is not made"))?;
        let h = p.eval_expr(expr, bound).map_err(|e| AskError::of(&e))?;
        json_of(p, &h, 0)
    }

    /// The value of `expr` in the kept program, kept as a value of it (for a host that asks
    /// several questions of one answer).
    pub fn value(&self, expr: &str, bound: &[(&str, &Handle)]) -> Result<Handle, AskError> {
        let p = self.program.as_ref().ok_or_else(|| AskError::other("the tools' program is not made"))?;
        p.eval_expr(expr, bound).map_err(|e| AskError::of(&e))
    }

    /// A value of the kept program as JSON.
    pub fn json(&self, h: &Handle) -> Result<Value, AskError> {
        let p = self.program.as_ref().ok_or_else(|| AskError::other("the tools' program is not made"))?;
        json_of(p, h, 0)
    }
}

/// The files a text includes, and those they include in turn, each once, with their texts
/// (`files` gives a file's text by the name an `include` writes; one not found is left out).
/// An `include … as name` is left out: its names are fields of `name`.
pub fn included_files(text: &str, files: &dyn Fn(&str) -> Option<String>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut todo: Vec<String> = includes_of(text);
    while let Some(name) = todo.pop() {
        if out.iter().any(|(n, _)| *n == name) {
            continue;
        }
        if let Some(t) = files(&name) {
            todo.extend(includes_of(&t));
            out.push((name, t));
        }
    }
    out.sort();
    out
}

fn includes_of(text: &str) -> Vec<String> {
    let Ok(p) = ast::parse_program_str(text) else { return vec![] };
    let mut out = Vec::new();
    for it in &p.items {
        if let ast::Item::Include(i) = it {
            if i.as_name.is_none() {
                out.push(i.file.clone());
                out.extend(i.more.iter().map(|(f, _)| f.clone()));
            }
        }
    }
    out
}

/// Whether an error of the program is a cancel (a newer edit or request).
pub fn cancelled(e: &graph_compiler::Error) -> bool {
    is_cancelled(e)
}

/// A value of the program written as JSON: a struct an object (its fields, then its entries by
/// key), a list an array, a text a string, a number a number, `true` and
/// `false`, `None` `null`, another id its name.
pub fn json_of(p: &BookProgram, h: &Handle, depth: usize) -> Result<Value, AskError> {
    if depth > 64 {
        return Err(AskError::other("an answer nested more than 64 deep"));
    }
    let err = |e: graph_compiler::Error| AskError::of(&e);
    Ok(match p.look(h).map_err(err)? {
        Look::Text(s) => Value::String(s),
        Look::Number(n) => n.parse::<i64>().map(Value::from).or_else(|_| n.parse::<f64>().map(Value::from)).unwrap_or(Value::String(n)),
        Look::Bool(b) => Value::Bool(b),
        Look::Tag(t) if t == "None" => Value::Null,
        Look::Tag(t) => Value::String(t),
        Look::List(items) => Value::Array(items.iter().map(|x| json_of(p, x, depth + 1)).collect::<Result<_, _>>()?),
        Look::Struct(names) => {
            let mut m = Map::new();
            for n in names {
                if let Some(f) = p.field_of(h, &n).map_err(err)? {
                    // (an entry is keyed by its key, `changes[uri]`, OPEN_QUESTIONS 159)
                    let key = match ast::entry_key(&n) {
                        Some(ast::EntryKey::Text(t) | ast::EntryKey::Number(t)) => t.to_string(),
                        None => n,
                    };
                    m.insert(key, json_of(p, &f, depth + 1)?);
                }
            }
            Value::Object(m)
        }
        Look::NotKnown => return Err(AskError::other("an answer holds a set of many values")),
        Look::Other(t) => Value::String(t),
    })
}

// ------------------------------------------------------------------ positions

/// The lines of a text, to count positions in.
pub struct Lines<'a> {
    lines: Vec<&'a str>,
}

impl<'a> Lines<'a> {
    pub fn of(text: &'a str) -> Lines<'a> {
        Lines { lines: text.split('\n').collect() }
    }
    /// The chars before `units` units of line `line` (from 0), counted in UTF-16 units when
    /// `utf16`, else in chars.
    pub fn chars_at(&self, line: usize, units: usize, utf16: bool) -> usize {
        let Some(l) = self.lines.get(line) else { return units };
        if !utf16 {
            return units;
        }
        let (mut u, mut n) = (0, 0);
        for c in l.chars() {
            if u >= units {
                break;
            }
            u += c.len_utf16();
            n += 1;
        }
        n
    }
    /// The units of the first `chars` chars of line `line`.
    pub fn units_at(&self, line: usize, chars: usize, utf16: bool) -> usize {
        let Some(l) = self.lines.get(line) else { return chars };
        if !utf16 {
            return chars;
        }
        l.chars().take(chars).map(char::len_utf16).sum::<usize>() + chars.saturating_sub(l.chars().count())
    }
}

/// A position as the language writes it (`{ line, col }`, from 1) of a line and a char from 0.
pub fn syntax_pos(line: usize, col: usize) -> String {
    format!("{{ line: {}, col: {} }}", line + 1, col + 1)
}
