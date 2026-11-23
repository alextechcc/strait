//! The notebook: the REPL as cells that are added, edited later and run again (book section
//! 13). A program is a set of statements, so the session is the statements of every cell,
//! whatever their order; running any cell runs the whole program again and every cell's
//! result is worked out afresh.
//!
//! A cell holds statements, and may end with a question (an expression, written without
//! `;`), or hold REPL commands, one a line (`:left name`, `:steps name`, `:defs`, `:rust`,
//! `:full name`). A statement that binds a name shows nothing (an error shows); each
//! expression on its own and each command shows its answer, the value written with the
//! library's view; an answer known to be in the library's `Html` comes with its page, for
//! the page to show. `:undo` takes back the
//! cell above it and `:drop name` every statement about `name`, in any cell; both are
//! carried out on the cells, and their own cells go.

use crate::examples::statements;
use graph_syntax::book as ast;

/// One cell: an id the page keeps, and its code.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub id: String,
    pub code: String,
}

/// A tab of the notebook: a file a cell may include by its name (`include "units.graph";`),
/// written as cells.
#[derive(Clone, Debug, PartialEq)]
pub struct Tab {
    pub name: String,
    pub cells: Vec<Cell>,
}

impl Tab {
    /// The file's text: its cells, parted by an empty line (a line of it is found in its
    /// cells by counting so).
    pub fn text(&self) -> String {
        self.cells
            .iter()
            .map(|c| c.code.as_str())
            .collect::<Vec<_>>()
            .join("\n\n")
    }
}

/// What a cell gives.
#[derive(Clone, Debug, PartialEq)]
pub struct CellResult {
    pub id: String,
    pub output: String,
    pub error: bool,
    /// The page of an answer known to be in `Html` (the last such answer of the cell).
    pub html: Option<String>,
    /// A plain Template's rendered text. Html is its subtype and uses `html` instead.
    pub template: Option<String>,
}

/// What running the notebook gives: the cells after `:undo`/`:drop`, each one's result, and
/// the statements that build (the session's program).
pub struct Run {
    pub cells: Vec<Cell>,
    pub results: Vec<CellResult>,
    pub typed: Vec<String>,
}

enum Piece {
    Statement(String),
    Question(String),
    Command(String),
}

fn pieces(code: &str) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut rest = String::new();
    for line in code.lines() {
        if line.trim_start().starts_with(':') {
            out.push(Piece::Command(line.trim().to_string()));
        } else {
            rest.push_str(line);
            rest.push('\n');
        }
    }
    for (_, s) in statements(&rest) {
        match ast::parse_program_str(&s) {
            Ok(p) if !p.items.is_empty() && s.trim_end().ends_with(';') => {
                out.push(Piece::Statement(s));
            }
            _ => out.push(Piece::Question(s.trim_end_matches(';').trim().to_string())),
        }
    }
    out
}

/// The expressions to re-evaluate with the inputs given in Runtime. Their synthetic
/// bindings are private to the worker and never become statements of the session.
pub(crate) fn questions(cells: &[Cell]) -> Vec<(String, Vec<(String, String)>)> {
    cells
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            let qs: Vec<_> = pieces(&c.code)
                .into_iter()
                .enumerate()
                .filter_map(|(k, p)| match p {
                    Piece::Question(expr) => Some((format!("__q{i}_{k}"), expr)),
                    _ => None,
                })
                .collect();
            (!qs.is_empty()).then(|| (c.id.clone(), qs))
        })
        .collect()
}

pub(crate) fn answer_questions(
    program: &graph_compiler::book::BookProgram,
    id: &str,
    names: &[String],
) -> CellResult {
    let mut result = CellResult {
        id: id.into(),
        output: String::new(),
        error: false,
        html: None,
        template: None,
    };
    let mut lines = Vec::new();
    for name in names {
        match program.view(name) {
            Ok(text) => lines.push(text),
            Err(e) => {
                result.error = true;
                let msg = e.message.replace(&format!("`{name}`"), "this");
                lines.push(format!("error {}: {}", e.code, msg));
            }
        }
        if let Ok(Some(preview)) = program.preview(name) {
            result.html = (preview.content_type == "text/html").then(|| preview.text.clone());
            result.template = (preview.content_type != "text/html").then_some(preview.text);
        }
    }
    result.output = lines.join("\n");
    result
}

/// Whether a statement is about `name` (its left is the name).
fn about(stmt: &str, name: &str) -> bool {
    ast::parse_program_str(stmt).is_ok_and(|p| {
        p.items.iter().any(|i| match i {
            ast::Item::Statement(st) => st.left.as_name().is_some_and(|n| n.name == name),
            ast::Item::Tag(t) => t.name.name == name,
            _ => false,
        })
    })
}

/// `:undo` and `:drop name`, carried out on the cells.
fn take_back(cells: Vec<Cell>) -> Vec<Cell> {
    let mut out: Vec<Cell> = Vec::new();
    let mut drops = Vec::new();
    for c in cells {
        let t = c.code.trim();
        if t == ":undo" {
            out.pop();
        } else if let Some(n) = t.strip_prefix(":drop ") {
            drops.push(n.trim().to_string());
        } else {
            out.push(c);
        }
    }
    for name in drops {
        for c in &mut out {
            let kept: Vec<String> = statements(&c.code)
                .into_iter()
                .map(|(_, s)| s)
                .filter(|s| !about(s, &name))
                .collect();
            c.code = kept.join("\n");
        }
        out.retain(|c| !c.code.trim().is_empty());
    }
    out
}

/// Runs every cell: the statements of all of them make the program, then each cell's result.
pub fn run(base: &str, cells: Vec<Cell>) -> Run {
    let cells = take_back(cells);
    let parts: Vec<Vec<Piece>> = cells.iter().map(|c| pieces(&c.code)).collect();
    let stmts = |i: usize| -> Vec<String> {
        parts[i]
            .iter()
            .filter_map(|p| match p {
                Piece::Statement(s) => Some(s.clone()),
                _ => None,
            })
            .collect()
    };
    // the cells whose statements build together; when all do not, those that do are found
    // a cell at a time (in passes, since a cell may read a name a later one defines)
    let mut good = vec![false; cells.len()];
    let mut errors: Vec<Option<String>> = vec![None; cells.len()];
    let all: Vec<String> = (0..cells.len()).flat_map(stmts).collect();
    if crate::repl_of(base, all).check().is_ok() {
        good.iter_mut().for_each(|g| *g = true);
    } else {
        loop {
            let mut progress = false;
            for i in 0..cells.len() {
                if good[i] {
                    continue;
                }
                let mut typed: Vec<String> = (0..cells.len())
                    .filter(|j| good[*j])
                    .flat_map(stmts)
                    .collect();
                typed.extend(stmts(i));
                match crate::repl_of(base, typed).check() {
                    Ok(()) => {
                        good[i] = true;
                        errors[i] = None;
                        progress = true;
                    }
                    Err(e) => errors[i] = Some(e),
                }
            }
            if !progress {
                break;
            }
        }
    }
    let typed: Vec<String> = (0..cells.len())
        .filter(|j| good[*j])
        .flat_map(stmts)
        .collect();
    let mut repl = crate::repl_of(base, typed.clone());
    // every question of every cell, asked in one program: `__q<i>_<k>: question;`
    let mut asked = String::new();
    for (i, ps) in parts.iter().enumerate() {
        if !good[i] && errors[i].is_some() {
            continue;
        }
        for (k, p) in ps.iter().enumerate() {
            if let Piece::Question(q) = p {
                asked.push_str(&format!("\n__q{i}_{k}: {q};"));
            }
        }
    }
    let compile = |src: String| {
        graph_compiler::Source::text(&src)
            .files(crate::files())
            .evaluate()
            .ok()
    };
    let program = compile(format!("{}{asked}", repl.program_text()));
    let mut results = Vec::new();
    for (i, c) in cells.iter().enumerate() {
        if let Some(e) = &errors[i] {
            if !good[i] {
                results.push(CellResult {
                    id: c.id.clone(),
                    output: e.clone(),
                    error: true,
                    html: None,
                    template: None,
                });
                continue;
            }
        }
        let mut lines = Vec::new();
        let mut error = false;
        let mut html = None;
        let mut template = None;
        for (k, p) in parts[i].iter().enumerate() {
            match p {
                Piece::Statement(..) => {}
                Piece::Question(q) => {
                    let name = format!("__q{i}_{k}");
                    let a = match program.as_ref().map(|p| p.view(&name)) {
                        Some(Ok(v)) => {
                            if let Some(p) = &program {
                                if let Ok(Some(preview)) = p.preview(&name) {
                                    html = (preview.content_type == "text/html")
                                        .then(|| preview.text.clone());
                                    template = (preview.content_type != "text/html")
                                        .then_some(preview.text);
                                }
                            }
                            v
                        }
                        _ => repl.line(q),
                    };
                    error |= a.starts_with("error");
                    lines.push(a);
                }
                Piece::Command(q) => {
                    let a = repl.line(q);
                    error |= a.starts_with("error");
                    lines.push(a);
                }
            }
        }
        results.push(CellResult {
            id: c.id.clone(),
            output: lines.join("\n"),
            error,
            html,
            template,
        });
    }
    Run {
        cells,
        results,
        typed,
    }
}
