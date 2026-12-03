//! "Show definition" in the notebook (`POST /api/definition`): what the word at a place of a
//! cell is, and where it is defined, worked out in the worker by the compiler's own name
//! resolution (`graph_compiler::book::definition`), not by matching text.
//!
//! The cells are written into one program with each statement at the line and column it has
//! in its cell (a statement starts on a line of its own, after as many spaces as its column),
//! so the compiler's places map back to a cell, a line and a column. A question (an
//! expression without `;`) is a statement only while it is asked about: only the one clicked
//! is written, under a name of its own. When the program with every cell does not build,
//! the cells the last run found in error are left out (the clicked one is kept); when that
//! does not build either, the answer is read from the syntax alone, and says so.
//!
//! A word of the language (`match`, `for`, …) is no name: it is answered from a short table
//! after the book, without a compile.

use crate::library;
use crate::notebook::Cell;
use graph_compiler::book::definition::{self as def, File, Kind};
use graph_syntax::book as ast;
use serde_json::{json, Value};

/// The words of the language, each with what the book says it is.
pub const WORDS: &[(&str, &str)] = &[
    ("match", "`match x { pattern => result, … }`: the result of the first arm whose pattern the value is in. Each arm is a scope: the names its pattern makes are new there (section 5)."),
    ("for", "`[e for p in xs]` changes or chooses the members of a list, and `name[k for p in xs]: v` gives a struct a member for each; there is no map or filter (section 7)."),
    ("in", "`p in xs` walks the list `xs` in a `for`; `in xs` on its own is the set of the list's members (sections 2, 7 and 8)."),
    ("is", "`x is P`: whether `x` fits the pattern `P`, a Bool; short for `match x { P => true, _ => false }`."),
    ("and", "`a and b`: both Bools true. `and`, `or` and `not` are for Bools (sections 2 and 9)."),
    ("or", "`a or b`: either Bool true. `and`, `or` and `not` are for Bools (sections 2 and 9)."),
    ("not", "`not b`: the other Bool. `and`, `or` and `not` are for Bools (sections 2 and 9)."),
    ("true", "One of the two Bools, `true` and `false` (section 2)."),
    ("false", "One of the two Bools, `true` and `false` (section 2)."),
    ("id", "`id` is a value unique to where it is written: `Name: id;`, and `{ id }` for a struct with an id of its own. On a definition it is a kind, shared by every value of it; on an instance, one thing. Inside a `for`, `id[k]` gives one per key `k`. Two places it is written are two different values, never equal (book, \"Identity\")."),
    ("never", "`never`: the set with nothing in it. A name whose set is `never` has no value (section 3)."),
    ("include", "`include \"file\";` makes a file's names usable here; a file is a scope of its own (sections 3 and 12). The web REPL reads no files."),
    ("as", "`include \"file\" as name;`: the file's statements become one struct of that name (section 12)."),
    ("extern", "`extern name: fn (A) => B = rust::path;` names a Rust function; `extern Name = rust::Type;` a Rust type (section 12)."),
    ("export", "`export` is not part of the language: Rust sees a name whose `build` says so, `name.build.visible: true;`, and `Name.build.rust: \"rust::Path\";` keeps a set's values in a Rust store (section 12)."),
    ("fn", "Written in `extern name: fn (A, B) => C`: a Rust function's inputs and output (section 12)."),
    ("_", "`_`: anything. In a pattern it fits anything and names nothing (sections 2 and 4)."),
];

/// The words that cannot be names but have no use yet (section 2).
pub(crate) const UNUSED: &[&str] = &[
    "any", "type", "if", "then", "else", "where", "impl", "static",
];

/// A piece of a cell: a statement (ends with `;`) or a question, with where it starts.
struct Chunk {
    text: String,
    statement: bool,
    /// The line (0-based, in the cell) and column (in characters) it starts at, and the line
    /// it ends on.
    line: usize,
    col: usize,
    last_line: usize,
    /// Where it ends (the line, 0-based in the cell, and the column just past its last char,
    /// its `;` when it has one).
    end: (usize, usize),
}

/// Where each name a cell's statements define is written: (the name, the first and the last
/// line of its statement, 0-based in the cell). A statement written last without its `;`
/// counts (the notebook puts the `;` back). The inline values sit at the end of the last.
pub fn statement_lines(code: &str) -> Vec<(String, usize, usize)> {
    let mut out = Vec::new();
    for ch in chunks(code).iter().filter(|c| c.statement) {
        let Ok(p) = ast::parse_program_str(&ch.text) else { continue };
        for it in &p.items {
            let name = match it {
                ast::Item::Statement(st) => st.left.as_name().map(|n| n.name.to_string()),
                _ => None,
            };
            if let Some(n) = name {
                out.push((n, ch.line, ch.last_line));
            }
        }
    }
    out
}

/// Where a name's value is shown in its cell: after the expression its statement writes
/// (`end`, line and column in characters, 0-based), with that expression as written
/// (`text`); and for a struct written in braces, after each field's expression the same way
/// (`fields`, by path: `order.qty`).
#[derive(Clone, Debug, PartialEq)]
pub struct NamePlace {
    pub name: String,
    pub first: usize,
    pub last: usize,
    pub end: (usize, usize),
    pub text: String,
    pub fields: Vec<(String, (usize, usize), String)>,
}

/// The places of the names a cell's statements define (`NamePlace`). The cell is read as a
/// file: a statement written last without its `;` counts, and a question written last is
/// left out.
pub fn name_places(code: &str) -> Vec<NamePlace> {
    // the text read: the cell, with a last statement's `;` put back, or a last question
    // blanked out (spaces keep every place where it is)
    let tries = {
        let mut t = vec![code.to_string(), format!("{code};")];
        // a last statement without its `;`, and a comment after it: the `;` goes where the
        // statement ends, before the comment
        if let Some(last) = chunks(code).last().filter(|c| c.statement && !code.trim_end().ends_with(';')) {
            let text = last.text.trim_end_matches(';');
            let tl: Vec<&str> = text.lines().collect();
            let end_line = last.line + tl.len().saturating_sub(1);
            let end_col = if tl.len() <= 1 { last.col + text.chars().count() } else { tl.last().map_or(0, |l| l.chars().count()) };
            let mut lines: Vec<String> = code.lines().map(str::to_string).collect();
            if let Some(l) = lines.get_mut(end_line) {
                let mut cs: Vec<char> = l.chars().collect();
                cs.insert(end_col.min(cs.len()), ';');
                *l = cs.into_iter().collect();
                t.insert(0, lines.join("\n"));
            }
        }
        if let Some(last) = chunks(code).last().filter(|c| !c.statement) {
            let mut lines: Vec<String> = code.lines().map(str::to_string).collect();
            for (k, l) in lines.iter_mut().enumerate() {
                if k > last.last_line || k < last.line {
                    continue;
                }
                let from = if k == last.line { last.col } else { 0 };
                *l = l.chars().enumerate().map(|(i, c)| if i >= from { ' ' } else { c }).collect();
            }
            t.push(lines.join("\n"));
        }
        t
    };
    let Some(program) = tries.iter().find_map(|t| ast::parse_program_str(t).ok()) else {
        return vec![];
    };
    let lines: Vec<Vec<char>> = code.lines().map(|l| l.chars().collect()).collect();
    let at = |lc: proc_macro2::LineColumn| (lc.line.saturating_sub(1), lc.column);
    let slice = |a: (usize, usize), b: (usize, usize)| -> String {
        let mut out = String::new();
        for k in a.0..=b.0.min(lines.len().saturating_sub(1)) {
            let l = &lines[k];
            let from = if k == a.0 { a.1.min(l.len()) } else { 0 };
            let to = if k == b.0 { b.1.min(l.len()) } else { l.len() };
            if k > a.0 {
                out.push('\n');
            }
            out.extend(&l[from..to.max(from)]);
        }
        out
    };
    fn fields(
        e: &ast::Expr,
        prefix: &str,
        out: &mut Vec<(String, (usize, usize), String)>,
        at: &dyn Fn(proc_macro2::LineColumn) -> (usize, usize),
        slice: &dyn Fn((usize, usize), (usize, usize)) -> String,
    ) {
        match &e.kind {
            ast::ExprKind::Struct { entries } => {
                for en in entries {
                    let ast::Entry::Statement(st) = en else { continue };
                    let Some(n) = st.left.as_name() else { continue };
                    if matches!(st.right.kind, ast::ExprKind::Outer { .. }) {
                        continue;
                    }
                    let path = format!("{prefix}.{}", n.name);
                    let (a, b) = (at(st.right.span.start()), at(st.right.span.end()));
                    out.push((path.clone(), b, slice(a, b)));
                    fields(&st.right, &path, out, at, slice);
                }
            }
            // an `f"…"` (`Template: { template, values }`) is a text, not fields of its own
            ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, .. }
                if matches!(&left.kind, ast::ExprKind::Name(n) if n.name == "Template")
                    && matches!(right.kind, ast::ExprKind::Struct { .. }) => {}
            ast::ExprKind::Binary { left, right, .. } => {
                fields(left, prefix, out, at, slice);
                fields(right, prefix, out, at, slice);
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for it in &program.items {
        let ast::Item::Statement(st) = it else { continue };
        let Some(n) = st.left.as_name() else { continue };
        let (a, b) = (at(st.right.span.start()), at(st.right.span.end()));
        let mut fs = Vec::new();
        fields(&st.right, &n.name, &mut fs, &at, &slice);
        out.push(NamePlace {
            name: n.name.to_string(),
            first: at(st.span.start()).0,
            last: at(st.span.end()).0,
            end: b,
            text: slice(a, b),
            fields: fs,
        });
    }
    out
}

/// The pieces of a cell's code, as the notebook takes them apart: its commands (`:…`, one
/// a line) left out, the rest cut at each `;` outside brackets and texts.
fn chunks(code: &str) -> Vec<Chunk> {
    let blanked: Vec<&str> = code
        .lines()
        .map(|l| {
            if l.trim_start().starts_with(':') {
                ""
            } else {
                l
            }
        })
        .collect();
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut start: Option<(usize, usize)> = None;
    let (mut depth, mut in_str, mut esc) = (0i32, false, false);
    let end = |cur: &mut String,
               start: &mut Option<(usize, usize)>,
               line: usize,
               out: &mut Vec<Chunk>| {
        if let Some((l, c)) = start.take() {
            let text = std::mem::take(cur);
            let t = text.trim_end();
            let reads = |x: &str| ast::parse_program_str(x).is_ok_and(|p| !p.items.is_empty());
            // a statement written last without its `;` is a statement (the notebook puts
            // the `;` back)
            let unended = !t.ends_with(';') && reads(&format!("{t};"));
            let statement = (t.ends_with(';') && reads(t)) || unended;
            let text = if unended {
                format!("{t};")
            } else if statement {
                t.to_string()
            } else {
                t.trim_end_matches(';').to_string()
            };
            if !text.trim().is_empty() {
                let end_line = l + t.matches('\n').count();
                let end_col = match t.rsplit_once('\n') {
                    Some((_, last)) => last.chars().count(),
                    None => c + t.chars().count(),
                };
                out.push(Chunk {
                    text,
                    statement,
                    line: l,
                    col: c,
                    last_line: line,
                    end: (end_line, end_col),
                });
            }
        }
        cur.clear();
    };
    for (li, line) in blanked.iter().enumerate() {
        let cs: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < cs.len() {
            let c = cs[i];
            if !in_str && c == '/' && cs.get(i + 1) == Some(&'/') {
                break;
            }
            if start.is_none() {
                if c.is_whitespace() {
                    i += 1;
                    continue;
                }
                start = Some((li, i));
            }
            cur.push(c);
            if in_str {
                if esc {
                    esc = false;
                } else if c == '\\' {
                    esc = true;
                } else if c == '"' {
                    in_str = false;
                }
            } else {
                match c {
                    '"' => in_str = true,
                    '{' | '[' | '(' => depth += 1,
                    '}' | ']' | ')' => depth -= 1,
                    ';' if depth <= 0 => {
                        depth = 0;
                        end(&mut cur, &mut start, li, &mut out);
                    }
                    _ => {}
                }
            }
            i += 1;
        }
        if start.is_some() {
            cur.push('\n');
        }
    }
    let last = blanked.len().saturating_sub(1);
    end(&mut cur, &mut start, last, &mut out);
    out
}

/// The program the cells make, and where each piece is in it.
pub(crate) struct Built {
    pub(crate) src: String,
    /// (first line in the program, cell, first line in the cell, lines).
    map: Vec<(usize, usize, usize, usize)>,
    /// The questions written after the cells (`tool_text`): (first line in the program, cell,
    /// where the question starts in the cell, where it ends).
    questions: Vec<(usize, usize, (usize, usize), (usize, usize))>,
}

/// The name a question of the cells is written under in the text the tools read
/// (`tool_text`): the host's own, left out of what is shown.
pub(crate) const QUESTION: &str = "__question_";

/// The text the language's tools read for the cells (`tools.rs`): `base`, then each cell's
/// lines as written, so that a name's doc comment is read with it and every place of a cell
/// is at the same column of a line of the text; a command (`:…`) and a question left blank, a
/// last statement's `;` put back, a cell that still does not read blank; then each question
/// that reads, as a statement of its own (`__question_<k>:` on a line, its text at the
/// column it has in its cell, `;` on the next line).
pub(crate) fn tool_text(base: &str, cells: &[Cell]) -> Built {
    let mut src = base.trim_end_matches('\n').to_string();
    // (the line each part starts on: `base` is the first, an empty one too)
    let mut lines = src.matches('\n').count() + 1;
    let mut map = Vec::new();
    let mut asked: Vec<(usize, Chunk)> = Vec::new();
    for (ci, c) in cells.iter().enumerate() {
        let mut ls: Vec<Vec<char>> = c.code.split('\n').map(|l| l.chars().collect()).collect();
        for l in ls.iter_mut() {
            if l.iter().collect::<String>().trim_start().starts_with(':') {
                l.iter_mut().for_each(|x| *x = ' ');
            }
        }
        let mut qs = Vec::new();
        for ch in chunks(&c.code) {
            let (el, ec) = ch.end;
            if ch.statement {
                // a last statement written without its `;`
                let ended = ls.get(el).and_then(|l| ec.checked_sub(1).and_then(|k| l.get(k))) == Some(&';');
                if !ended {
                    if let Some(l) = ls.get_mut(el) {
                        l.insert(ec.min(l.len()), ';');
                    }
                }
                continue;
            }
            for (k, l) in ls.iter_mut().enumerate().take(el + 1).skip(ch.line) {
                let from = if k == ch.line { ch.col } else { 0 };
                let to = if k == el { ec.min(l.len()) } else { l.len() };
                l.iter_mut().take(to).skip(from).for_each(|x| *x = ' ');
            }
            qs.push(ch);
        }
        let mut text: String = ls.iter().map(|l| l.iter().collect::<String>()).collect::<Vec<_>>().join("\n");
        if ast::parse_program_str(&text).is_err() {
            text = "\n".repeat(ls.len().saturating_sub(1));
            qs.clear();
        }
        src.push('\n');
        lines += 1;
        map.push((lines, ci, 0, ls.len()));
        src.push_str(&text);
        lines += ls.len() - 1;
        asked.extend(qs.into_iter().map(|q| (ci, q)));
    }
    let mut questions = Vec::new();
    for (k, (ci, q)) in asked.into_iter().enumerate() {
        let written = format!("{QUESTION}{k}:\n{}{}\n;", " ".repeat(q.col), q.text);
        if ast::parse_program_str(&written).is_err() {
            continue;
        }
        src.push('\n');
        src.push_str(&written);
        questions.push((lines + 2, ci, (q.line, q.col), q.end));
        lines += written.matches('\n').count() + 1;
    }
    src.push('\n');
    Built { src, map, questions }
}

/// The program the statements of the cells make after `base` (the questions left out, and
/// the cells in `bad`, which do not build), for what reads the whole program at once.
pub(crate) fn statements_program(base: &str, cells: &[Cell], bad: &[String]) -> Built {
    let parts: Vec<Vec<Chunk>> = cells.iter().map(|c| chunks(&c.code)).collect();
    build(base, &parts, |ci, _, ch| ch.statement && !bad.contains(&cells[ci].id))
}

fn build(base: &str, cells: &[Vec<Chunk>], keep: impl Fn(usize, usize, &Chunk) -> bool) -> Built {
    let mut src = base.to_string();
    let mut lines = src.matches('\n').count() + 1;
    let mut map = Vec::new();
    for (ci, cs) in cells.iter().enumerate() {
        for (k, ch) in cs.iter().enumerate() {
            if !keep(ci, k, ch) {
                continue;
            }
            src.push('\n');
            lines += 1;
            if !ch.statement {
                src.push_str("__definition_question:\n");
                lines += 1;
            }
            map.push((lines, ci, ch.line, ch.last_line - ch.line + 1));
            src.push_str(&" ".repeat(ch.col));
            src.push_str(&ch.text);
            lines += ch.text.matches('\n').count();
            if !ch.statement {
                src.push_str("\n;");
                lines += 1;
            }
        }
    }
    Built { src, map, questions: vec![] }
}

impl Built {
    /// The cell and the line in it of a line of the program.
    pub(crate) fn cell_line(&self, line: usize) -> Option<(usize, usize)> {
        self.map
            .iter()
            .find(|(at, _, _, n)| *at <= line && line < at + n)
            .map(|(at, ci, l, _)| (*ci, l + (line - at)))
    }
    /// The line of the text the tools read (from 1) of a line and column of a cell: a
    /// question's own when they are in one (`tool_text`).
    pub(crate) fn text_line(&self, cell: usize, line: usize, col: usize) -> Option<usize> {
        let asked = self.questions.iter().find(|(_, ci, a, z)| *ci == cell && *a <= (line, col) && (line, col) <= *z);
        match asked {
            Some((at, _, (l, _), _)) => Some(at + (line - l)),
            None => self.program_line(cell, line),
        }
    }
    /// The cell and the line in it of a line of the text the tools read, the questions'
    /// lines too.
    pub(crate) fn text_cell_line(&self, line: usize) -> Option<(usize, usize)> {
        let asked = self.questions.iter().find(|(at, _, (l, _), (e, _))| *at <= line && line <= at + (e - l));
        match asked {
            Some((at, ci, (l, _), _)) => Some((*ci, l + (line - at))),
            None => self.cell_line(line),
        }
    }
    pub(crate) fn program_line(&self, cell: usize, line: usize) -> Option<usize> {
        self.map
            .iter()
            .find(|(_, ci, l, n)| *ci == cell && *l <= line && line < l + n)
            .map(|(at, _, l, _)| at + (line - l))
    }
}

/// The character offset of a line and column of a text.
pub(crate) fn offset_of(code: &str, line: usize, col: usize) -> usize {
    code.lines()
        .take(line)
        .map(|l| l.chars().count() + 1)
        .sum::<usize>()
        + col
}

/// The word (letters, digits, `_`) at a character offset, with where it starts: the word
/// the offset is in or just after.
pub(crate) fn word_at(code: &str, offset: usize) -> Option<(String, usize)> {
    let cs: Vec<char> = code.chars().collect();
    let w = |c: char| c.is_alphanumeric() || c == '_';
    let mut at = offset.min(cs.len());
    if at < cs.len() && cs[at] == '^' {
        at += 1;
    }
    if !(at < cs.len() && w(cs[at])) && at > 0 && w(cs[at - 1]) {
        at -= 1;
    }
    if at >= cs.len() || !w(cs[at]) {
        return None;
    }
    let mut s = at;
    while s > 0 && w(cs[s - 1]) {
        s -= 1;
    }
    let mut e = at;
    while e < cs.len() && w(cs[e]) {
        e += 1;
    }
    Some((cs[s..e].iter().collect(), s))
}

/// The library's source of the definition a line of `prelude.graph` is in (its top-level
/// statement, at most 40 lines from the line asked for on), and the line it starts at.
pub(crate) fn library_source(line: usize) -> (String, usize) {
    let src = graph_compiler::book::library::LIBRARY_SOURCE;
    let lines: Vec<&str> = src.lines().collect();
    let (mut first, mut last) = (line, line);
    if let Some((_, a, z)) = library_statement(line) {
        (first, last) = (a, z);
    }
    if last - first >= 40 {
        first = line.saturating_sub(3).max(first);
        last = (first + 39).min(last);
    }
    let last = last.min(lines.len());
    (lines[first.saturating_sub(1)..last].join("\n"), first)
}

thread_local! {
    /// The library's statements, each with its name (when its left is one) and its first and
    /// last line in `LIBRARY_SOURCE`: read once in a worker.
    static LIBRARY_STATEMENTS: Vec<(Option<String>, usize, usize)> = match ast::parse_program_str(graph_compiler::book::library::LIBRARY_SOURCE) {
        Ok(p) => p.items.iter().map(|i| {
            let name = match i {
                ast::Item::Statement(st) => st.left.as_name().map(|n| n.name.to_string()),
                _ => None,
            };
            (name, i.span().start().line, i.span().end().line)
        }).collect(),
        Err(_) => vec![],
    };
}

/// The statement of the library a line of `LIBRARY_SOURCE` is in: its name (when its left is
/// one), its first and its last line.
pub(crate) fn library_statement(line: usize) -> Option<(Option<String>, usize, usize)> {
    LIBRARY_STATEMENTS.with(|ss| ss.iter().find(|(_, a, z)| *a <= line && line <= *z).cloned())
}

pub(crate) fn entry_json(e: &library::Entry) -> Value {
    json!({ "name": e.name, "group": e.group, "give": e.give, "read": e.read, "about": e.about })
}

/// The word at `offset` (characters) of cell `cell`: the word, where it starts (in chars of
/// the cell), its line in the cell and its column; or the answer when there is no name there
/// to look for (no such cell, no word, a word of the language: the table above).
pub(crate) fn word_here(cells: &[Cell], cell: usize, offset: usize) -> Result<(String, usize, usize, usize), Value> {
    let Some(code) = cells.get(cell).map(|c| c.code.as_str()) else {
        return Err(json!({ "found": false, "why": "no such cell" }));
    };
    let Some((word, wstart)) = word_at(code, offset) else {
        return Err(json!({ "found": false, "why": "no name here" }));
    };
    let before = code.chars().nth(wstart.wrapping_sub(1)).filter(|_| wstart > 0);
    let field = before == Some('.');
    let head: String = code.chars().take(wstart).collect();
    let cl = head.matches('\n').count();
    let cc = head.rsplit('\n').next().map_or(0, |l| l.chars().count());
    let span = json!({ "from": wstart, "to": wstart + word.chars().count() });
    if !field {
        if let Some((_, about)) = WORDS.iter().find(|(w, _)| *w == word) {
            return Err(json!({ "found": true, "name": word, "kind": "keyword", "about": about, "at": span, "places": [] }));
        }
        if UNUSED.contains(&word.as_str()) {
            return Err(json!({ "found": true, "name": word, "kind": "keyword", "about": "A word of the language kept for later: it cannot be a name, and nothing uses it yet (section 2).", "at": span, "places": [] }));
        }
    }
    Ok((word, wstart, cl, cc))
}

/// What the word at `offset` (characters) of cell `cell` is, and where it is defined.
/// `bad` are the cells the last run found in error.
pub fn definition(base: &str, cells: &[Cell], cell: usize, offset: usize, bad: &[String]) -> Value {
    let (word, wstart, cl, cc) = match word_here(cells, cell, offset) {
        Ok(w) => w,
        Err(answer) => return answer,
    };
    let span = json!({ "from": wstart, "to": wstart + word.chars().count() });
    let parts: Vec<Vec<Chunk>> = cells.iter().map(|c| chunks(&c.code)).collect();
    let Some(clicked) = parts[cell]
        .iter()
        .rposition(|ch| (ch.line, ch.col) <= (cl, cc))
        .filter(|k| cl <= parts[cell][*k].last_line)
    else {
        return json!({ "found": false, "why": "no name here" });
    };
    let ok_cell = |ci: usize| !bad.contains(&cells[ci].id);
    let tries: [Box<dyn Fn(usize, usize, &Chunk) -> bool>; 2] = [
        Box::new(|ci, k, ch: &Chunk| ch.statement || (ci == cell && k == clicked)),
        Box::new(|ci, k, ch: &Chunk| (ci == cell && k == clicked) || (ch.statement && ok_cell(ci))),
    ];
    let mut answer = None;
    for keep in tries.iter() {
        let b = build(base, &parts, keep);
        let Some(line) = b.program_line(cell, cl) else {
            continue;
        };
        match def::uses_at(&b.src, crate::files(), line, cc) {
            Ok(Some((d, uses))) => {
                let built = d.built;
                answer = Some((b, d, uses));
                if built {
                    break;
                }
            }
            Ok(None) => {
                answer = None;
                break;
            }
            Err(e) => {
                return json!({ "found": false, "why": format!("this cell does not read yet: {e}") })
            }
        }
    }
    let Some((b, d, uses)) = answer else {
        return json!({ "found": false, "why": "no name here" });
    };
    // every place of the cells that writes the same thing (the compiler's resolution)
    let uses_json: Vec<Value> = uses
        .iter()
        .filter_map(|u| {
            let (ci, l) = b.cell_line(u.line)?;
            let code = &cells[ci].code;
            Some(json!({
                "cell": cells[ci].id, "index": ci, "line": l,
                "from": offset_of(code, l, u.col), "to": offset_of(code, l, u.end_col),
                "defines": u.defines,
            }))
        })
        .collect();
    // the doc comment of where it is defined: the `///` lines above its first place
    let mut doc: Option<String> = None;
    let mut places = Vec::new();
    for p in &d.places {
        match &p.file {
            File::Program => {
                if let Some((ci, l)) = b.cell_line(p.line) {
                    let code = &cells[ci].code;
                    if doc.is_none() {
                        doc = crate::docs::doc_at(code, l, p.col);
                    }
                    let text = code.lines().nth(l).unwrap_or("").trim().to_string();
                    let last = b.cell_line(p.last_line).map_or(l, |(_, x)| x);
                    places.push(json!({
                        "where": "cell", "cell": cells[ci].id, "index": ci,
                        "line": l, "last_line": last, "col": p.col,
                        "from": offset_of(code, l, p.col), "to": offset_of(code, l, p.end_col),
                        "text": text,
                    }));
                }
            }
            File::Library => {
                if doc.is_none() {
                    doc = crate::docs::doc_at(
                        graph_compiler::book::library::LIBRARY_SOURCE,
                        p.line.saturating_sub(1),
                        p.col,
                    );
                }
                let (source, from) = library_source(p.line);
                places.push(json!({
                    "where": "library", "of": p.of, "line": p.line, "source": source,
                    // (the library's file the line is in: its lines are counted in the whole)
                    "file": graph_compiler::book::library::library_file_at(p.line).0,
                    "source_line": from,
                }));
            }
            // a file this page has (`crate::FILES`), named by its module (its file's name)
            File::Included(m) => {
                // (a tab of the notebook first: its file is that tab's text)
                match crate::all_files().iter().find(|(path, _)| {
                    let name = crate::file_name(path);
                    m.as_deref() == name.strip_suffix(".graph")
                }) {
                    Some((path, text)) => {
                        let name = crate::file_name(path);
                        if doc.is_none() {
                            doc = crate::docs::doc_at(text, p.line.saturating_sub(1), p.col);
                        }
                        let line = text
                            .lines()
                            .nth(p.line.saturating_sub(1))
                            .unwrap_or("")
                            .trim();
                        places.push(json!({ "where": "loaded", "file": name, "line": p.line, "text": line }));
                    }
                    None => places.push(json!({ "where": "included", "file": m })),
                }
            }
        }
    }
    let kind = match d.kind {
        Kind::Name => "name",
        Kind::Field => "field",
        Kind::Local => "local",
        Kind::Set => "set",
        Kind::Nothing => "nothing",
    };
    // the Library panel's entry: the field's own, else the library struct it belongs to
    let of = d
        .provided
        .as_ref()
        .and_then(|p| p.of.clone())
        .or_else(|| d.places.iter().find_map(|p| p.of.clone()));
    let on = d.provided.as_ref().map(|p| p.on.clone());
    let library_thing = d.kind == Kind::Set
        || d.places.iter().any(|p| p.file == File::Library)
        || d.provided.is_some();
    let entry = if library_thing {
        library::entry_for(&d.name, on.as_deref())
            .or_else(|| of.as_deref().and_then(|o| library::entry_for(o, None)))
    } else {
        None
    };
    let about = match (&d.provided, d.kind) {
        (Some(p), _) if d.places.is_empty() => Some(format!(
            "Provided by the compiler: {} has it (section 10, “What a value already has”). The language cannot write it, so prelude.graph does not.",
            match p.on.as_str() {
                "struct" => "the struct".to_string(),
                k => format!("every {k}"),
            }
        )),
        (Some(_), _) => Some("Written in prelude.graph; the compiler's provided part answers it where the language cannot, such as for values that arrive while the program runs (section 10).".to_string()),
        (None, Kind::Set) => Some("A set that comes with the language (section 2).".to_string()),
        (None, Kind::Nothing) => Some("Nothing here defines it.".to_string()),
        _ => None,
    };
    json!({
        "found": d.kind != Kind::Nothing || !places.is_empty(),
        "uses": uses_json,
        "doc": doc,
        "name": d.name,
        "kind": kind,
        "value": d.value,
        "here": d.here,
        "built": d.built,
        "places": places,
        "provided": d.provided.as_ref().map(|p| json!({ "on": p.on, "of": p.of })),
        "entry": entry.map(entry_json),
        "about": about,
        "at": span,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_keep_their_places() {
        let cs = chunks("a: 1;  b: { x: 1;\n y: 2 };\n:steps a\n  a + 1");
        assert_eq!(cs.len(), 3);
        assert_eq!((cs[0].line, cs[0].col, cs[0].statement), (0, 0, true));
        assert_eq!((cs[1].line, cs[1].col, cs[1].last_line), (0, 7, 1));
        assert_eq!((cs[2].line, cs[2].col, cs[2].statement), (3, 2, false));
        assert_eq!(cs[2].text, "a + 1");
    }

    #[test]
    fn where_each_name_is_written() {
        let ls = statement_lines("// a note\nx: 3;\nRoom: {\n  w: Int32,\n  h: Int32 };\nx + 1");
        assert_eq!(ls, vec![("x".into(), 1, 1), ("Room".into(), 2, 4)]);
        assert_eq!(statement_lines("a: 1; b: 2\n"), vec![("a".into(), 0, 0), ("b".into(), 0, 0)]);
    }

    #[test]
    fn where_each_value_goes() {
        let ps = name_places("n: Int32;\nOrder: {\n  qty: in 1..=9,\n  twice: qty * 2,\n};\nn + 1");
        assert_eq!(ps.len(), 2);
        assert_eq!((ps[0].end, ps[0].text.as_str()), ((0, 8), "Int32"));
        assert_eq!(ps[1].fields, vec![
            ("Order.qty".to_string(), (2, 15), "in 1..=9".to_string()),
            ("Order.twice".to_string(), (3, 16), "qty * 2".to_string()),
        ]);
        // a statement written last without its `;`, with a comment after it or not
        assert_eq!(name_places("x: 3")[0].end, (0, 4));
        assert_eq!(name_places("x: { a: 3 }   // a comment")[0].end, (0, 11));
    }

    #[test]
    fn words() {
        assert_eq!(word_at("x.text_after", 5), Some(("text_after".into(), 2)));
        assert_eq!(word_at("^ab", 0), Some(("ab".into(), 1)));
        assert_eq!(word_at("ab ", 2), Some(("ab".into(), 0)));
        assert_eq!(word_at(" + ", 1), None);
    }
}
