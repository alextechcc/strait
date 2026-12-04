//! The notebook: the REPL as cells that are added, edited later and run again (book section
//! 13). A program is a set of statements, so the session is the statements of every cell,
//! whatever their order; running any cell runs the whole program again and every cell's
//! result is worked out afresh.
//!
//! A cell holds statements, and may end with a question (an expression, written without
//! `;`), or hold REPL commands, one a line (`:left name`, `:steps name`, `:defs`, `:rust`,
//! `:full name`, `:type expression`, `:assert-type expression = set`). What a cell shows
//! follows IPython's rule: only what its last line leaves
//! without a `;`. A statement ending in `;` shows nothing (an error shows); a statement
//! written last without its `;` (`x: 3`) is a statement all the same (the notebook puts the
//! `;` in the program; the language is not changed) and shows the value of the names it
//! defines; an expression without `;` shows its value, and with one (`x + 1;`) nothing; each
//! command shows its answer. A value is written with the library's view; an answer known to
//! be in the library's `Html` comes with its page, for the page to show. `:undo` takes back the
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
    /// A page on events (a `BrowserPage`): its program is started, and its events handed
    /// in (`live.rs`).
    pub live: Option<Live>,
    /// The other ways the value says it is written, as `(label, text)`: its `display` and
    /// its `repr`, read like any field (book section 10), each when it is a text that differs
    /// from the view (a number's `display` is its view, and is not said twice). Only for a
    /// cell that shows one value.
    pub views: Vec<(String, String)>,
}

/// The value's `display` and `repr` (read as fields, as `format`'s `{}` and `{:?}` read
/// them), each when it is a text other than `view`, the view the cell shows already.
pub(crate) fn own_views(program: &graph_compiler::book::BookProgram, name: &str, view: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (label, field) in [("Display", "display"), ("Repr", "repr")] {
        let Ok(written) = program.show(&format!("{name}.{field}")) else { continue };
        // a text is written in quotes, with JSON's escapes
        let Some(text) = written.starts_with('"').then(|| serde_json::from_str::<String>(&written).ok()).flatten() else { continue };
        if text != view && !out.iter().any(|(_, t): &(String, String)| *t == text) {
            out.push((label.to_string(), text));
        }
    }
    out
}

/// A page a cell shows that runs on events: the program it runs (`src`), the page's name
/// (`root`), the events handed in so far (`handed`, which start it again), and its log.
#[derive(Clone, Debug, PartialEq)]
pub struct Live {
    pub root: String,
    pub src: String,
    pub handed: Vec<crate::live::Handed>,
    pub log: Vec<String>,
    /// How many of the events kept were not handed in again (no longer fitting the program,
    /// or past the time a run may take).
    pub left_out: usize,
}

/// The id of the result that is the program's page when no cell names it: the Application
/// tab shows it ("The page"), and its events are kept under it as a cell's are.
pub const APP_PAGE: &str = "app-page";

/// The events handed in to the pages kept, by the id of the cell that shows each.
pub type Kept = std::collections::HashMap<String, Vec<crate::live::Handed>>;

/// The pages on events of the program `src`: the things that send `browser` a page when the
/// program starts (`html.graph`'s `BrowserPage`), by the names of their ids. A question that
/// names one is shown as that page, run on events. (Only a program that writes
/// `BrowserPage` is started to find out.)
/// The program started is given back, for the first page to run on, with what it sent at its
/// first look.
fn page_ids(src: &str) -> (std::collections::HashSet<String>, Option<(graph_html::run::Running, Vec<graph_html::run::Out>)>) {
    // (a program with no list of any length takes no event)
    if !src.contains("BrowserPage") && !src.contains("EventHandler") && !(src.contains("; _]") && src.contains("{ id")) {
        return Default::default();
    }
    match graph_html::run::Running::new(src, None, crate::files()) {
        Ok((mut run, first)) => {
            let ids: std::collections::HashSet<String> = first
                .iter()
                .filter_map(|o| match o {
                    graph_html::run::Out::Patch { page, .. } => Some(page.clone()),
                    _ => None,
                })
                .collect();
            // a program that takes events but shows no page: run all the same, by no page
            if ids.is_empty() && run.app().inputs().is_empty() {
                return Default::default();
            }
            (ids, Some((run, first)))
        }
        Err(_) => Default::default(),
    }
}

/// The page `root` of the program `src` started on events, with the events `kept` handed in
/// again (those that no longer fit are left out): its HTML, and what the session keeps.
/// It runs on the program `started` already, when there is one.
pub fn start_live(
    started: Option<(graph_html::run::Running, Vec<graph_html::run::Out>)>,
    src: &str,
    root: &str,
    kept: &[crate::live::Handed],
) -> Result<(String, Live), String> {
    let budget = crate::live::REPLAY_BUDGET;
    let (mut p, left_out) = match started {
        Some((run, first)) => crate::live::PageRun::on(run, first, root, kept, budget)?,
        None => crate::live::PageRun::start(src, root, kept, budget)?,
    };
    let html = p.html()?;
    Ok((html, Live { root: root.into(), src: src.into(), handed: p.handed().to_vec(), log: p.log(), left_out }))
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
    /// A statement written without its `;` (the `;` is put back here), and the names it
    /// defines, whose values the cell shows.
    Shown(String, Vec<String>),
    Question(String),
    /// An expression ended with `;`: nothing to show.
    Quiet,
    Command(String),
}

/// The names a statement's left makes.
fn names_of(stmt: &str) -> Vec<String> {
    ast::parse_program_str(stmt)
        .map(|p| {
            p.items
                .iter()
                .flat_map(|i| match i {
                    ast::Item::Statement(st) => match &st.left {
                        ast::Left::Pattern(p) => p.names().into_iter().map(|n| n.name.to_string()).collect(),
                        ast::Left::Condition(_) => vec![],
                    },
                    _ => vec![],
                })
                .collect()
        })
        .unwrap_or_default()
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
    for (_, whole) in statements(&rest) {
        // a `// silence:` comment ending the last line stays after the `;` (`statements`)
        let (s, silence) = trailing_silence(&whole);
        let ended = s.trim_end().ends_with(';');
        let reads = |t: &str| ast::parse_program_str(t).is_ok_and(|p| !p.items.is_empty());
        if ended && reads(s) {
            out.push(Piece::Statement(whole.clone()));
        } else if !ended && reads(&format!("{s};")) {
            let st = format!("{};{silence}", s.trim_end());
            let names = names_of(&st);
            out.push(Piece::Shown(st, names));
        } else if ended && ast::parse_expr_str(s.trim_end().trim_end_matches(';')).is_ok() {
            out.push(Piece::Quiet);
        } else {
            // (a question is asked as a name of its own: its comment is not kept)
            out.push(Piece::Question(s.trim_end_matches(';').trim().to_string()));
        }
    }
    out
}

/// A statement's text without the `// silence:` comment that ends its last line, and that
/// comment (with the spaces before it), or nothing.
fn trailing_silence(s: &str) -> (&str, &str) {
    let last = s.rfind('\n').map_or(0, |i| i + 1);
    match s[last..].find("// silence:") {
        // (not inside a text: the quotes before it are paired)
        Some(at) if s[last..last + at].matches('"').count() % 2 == 0 => {
            let code = s[..last + at].trim_end();
            (code, &s[code.len()..])
        }
        _ => (s, ""),
    }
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
                .flat_map(|(k, p)| match p {
                    Piece::Question(expr) => vec![(format!("__q{i}_{k}"), expr)],
                    // a statement shown: the value of each name it defines
                    Piece::Shown(_, names) => names
                        .into_iter()
                        .enumerate()
                        .map(|(j, n)| (format!("__q{i}_{k}_{j}"), n))
                        .collect(),
                    _ => vec![],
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
        live: None,
        views: Vec::new(),
    };
    let mut lines = Vec::new();
    for name in names {
        match program.view(name) {
            Ok(text) => {
                result.views = if names.len() == 1 { own_views(program, name, &text) } else { Vec::new() };
                lines.push(text)
            }
            Err(e) => {
                result.error = true;
                let msg = e.text().replace(&format!("`{name}`"), "this");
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
    run_keeping(base, cells, &Kept::new())
}

/// The same, a page on events started with the events handed in to it before (`kept`, by cell id).
pub fn run_keeping(base: &str, cells: Vec<Cell>, kept: &Kept) -> Run {
    run_answering(base, cells, kept, &[])
}

/// The same, answering only the cells `only` names (all when it is empty): when the
/// Application tab's questions are new and the cells are as they were, only those are
/// answered (the cells' own answers stand). Every statement is still in the program.
pub fn run_answering(base: &str, cells: Vec<Cell>, kept: &Kept, only: &[String]) -> Run {
    let cells = take_back(cells);
    let answered = |c: &Cell| only.is_empty() || only.contains(&c.id);
    let parts: Vec<Vec<Piece>> = cells.iter().map(|c| pieces(&c.code)).collect();
    let stmts = |i: usize| -> Vec<String> {
        parts[i]
            .iter()
            .filter_map(|p| match p {
                Piece::Statement(s) | Piece::Shown(s, _) => Some(s.clone()),
                _ => None,
            })
            .collect()
    };
    // the cells whose statements build together; when all do not, those that do are found
    // a cell at a time (in passes, since a cell may read a name a later one defines)
    let mut good = vec![false; cells.len()];
    let mut errors: Vec<Option<String>> = vec![None; cells.len()];
    let all: Vec<String> = (0..cells.len()).flat_map(stmts).collect();
    // every question of every cell, asked in one program: `__q<i>_<k>: question;`
    // (each with the cell it is of)
    let asked_lines = |good: &[bool], errors: &[Option<String>]| -> Vec<(usize, String)> {
        let mut asked = Vec::new();
        for (i, ps) in parts.iter().enumerate() {
            if !good[i] && errors[i].is_some() || !answered(&cells[i]) {
                continue;
            }
            for (k, p) in ps.iter().enumerate() {
                match p {
                    Piece::Question(q) => asked.push((i, format!("\n__q{i}_{k}: {q};"))),
                    Piece::Shown(_, names) => {
                        for (j, n) in names.iter().enumerate() {
                            asked.push((i, format!("\n__q{i}_{k}_{j}: {n};")));
                        }
                    }
                    _ => {}
                }
            }
        }
        asked
    };
    let asked_of = |good: &[bool], errors: &[Option<String>]| -> String {
        asked_lines(good, errors).into_iter().map(|(_, q)| q).collect()
    };
    let compile = |src: String| {
        graph_compiler::Source::text(&src)
            .files(crate::files())
            .evaluate()
            .ok()
    };
    // the program with every question asked builds: so does every cell (a question adds a
    // name, and no statement a program needs); else the cells are checked, as below
    let whole = crate::repl_of(base, all);
    let mut program = compile(format!("{}{}", whole.program_text(), asked_of(&vec![true; cells.len()], &errors)));
    if program.is_some() || whole.check().is_ok() {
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
    let asked = asked_of(&good, &errors);
    if program.is_none() {
        program = compile(format!("{}{asked}", repl.program_text()));
    }
    // the warnings of each cell: those whose place is on the lines of its statements, or of
    // its questions (asked after them)
    let mut warned: Vec<Vec<String>> = vec![Vec::new(); cells.len()];
    if let Some(p) = &program {
        let of: Vec<usize> = (0..cells.len()).filter(|j| good[*j]).flat_map(|j| vec![j; stmts(j).len()]).collect();
        let mut ranges: Vec<(usize, (usize, usize))> = of.into_iter().zip(repl.typed_lines()).collect();
        let mut line = repl.program_text().matches('\n').count() + 1;
        for (i, q) in asked_lines(&good, &errors) {
            let first = line + 1;
            line += q.matches('\n').count();
            ranges.push((i, (first, line)));
        }
        for w in p.own_warnings() {
            if let Some((i, _)) = ranges.iter().find(|(_, (a, b))| (*a..=*b).contains(&w.line())) {
                warned[*i].push(graph_repl::repl::warning_text(&w));
            }
        }
    }
    // the pages on events of the program as typed, and where their results are
    let (pages_of, mut started) = page_ids(&repl.program_text());
    let mut pages: Vec<(usize, String)> = Vec::new();
    let mut results = Vec::new();
    for (i, c) in cells.iter().enumerate() {
        if !answered(c) {
            continue;
        }
        if let Some(e) = &errors[i] {
            if !good[i] {
                results.push(CellResult {
                    id: c.id.clone(),
                    output: e.clone(),
                    error: true,
                    html: None,
                    template: None,
                    live: None,
                    views: Vec::new(),
                });
                continue;
            }
        }
        let mut lines = Vec::new();
        let mut error = false;
        let mut html = None;
        let mut template = None;
        let mut views = Vec::new();
        for (k, p) in parts[i].iter().enumerate() {
            let asked: Vec<(String, String)> = match p {
                Piece::Question(q) => vec![(format!("__q{i}_{k}"), q.clone())],
                Piece::Shown(_, names) => names
                    .iter()
                    .enumerate()
                    .map(|(j, n)| (format!("__q{i}_{k}_{j}"), n.clone()))
                    .collect(),
                _ => vec![],
            };
            for (name, q) in &asked {
                {
                    let name = name.as_str();
                    let a = match program.as_ref().map(|p| p.view(name)) {
                        Some(Ok(v)) => {
                            if let Some(p) = &program {
                                if let Ok(Some(preview)) = p.preview(name) {
                                    html = (preview.content_type == "text/html")
                                        .then(|| preview.text.clone());
                                    template = (preview.content_type != "text/html")
                                        .then_some(preview.text);
                                }
                                if !pages_of.contains(q) {
                                    views = own_views(p, name, &v);
                                }
                            }
                            v
                        }
                        // the REPL's answer, from the program every question is asked in
                        _ => match &program {
                            Some(p) => repl.answer_in(p, name, q),
                            None => repl.line(q),
                        },
                    };
                    // a page on events is started once every cell is answered (its value as a
                    // whole may not be written: it waits for its events)
                    let a = match pages_of.contains(q) {
                        true => {
                            pages.push((results.len(), q.clone()));
                            format!("{q}: a page on events")
                        }
                        false => a,
                    };
                    error |= a.starts_with("error");
                    lines.push(a);
                }
            }
            if let Piece::Command(q) = p {
                let a = repl.line(q);
                error |= a.starts_with("error");
                lines.push(a);
            }
        }
        lines.append(&mut warned[i]);
        results.push(CellResult {
            id: c.id.clone(),
            output: lines.join("\n"),
            error,
            html,
            template,
            live: None,
            // (the other ways of one value: a cell of more shows only their views)
            views: if lines.len() == 1 { views } else { Vec::new() },
        });
    }
    // the pages on events, each started on the program as typed (the questions are not
    // part of it: a question that names a thing would be a second thing with its id), its
    // events handed in again
    let src = repl.program_text();
    // a program whose page no cell names is shown by the Application tab: its page is the
    // result `APP_PAGE` (the first page the program sends at the start, by name)
    // (one that takes events and shows no page is run by its inputs alone: root "")
    if pages.is_empty() && started.is_some() {
        let mut ids: Vec<&String> = pages_of.iter().filter(|n| n.chars().all(|c| c.is_alphanumeric() || c == '_')).collect();
        ids.sort();
        let root = ids.first().map(|r| r.to_string()).unwrap_or_default();
        {
            pages.push((results.len(), root.clone()));
            results.push(CellResult {
                id: APP_PAGE.into(),
                output: match root.as_str() {
                    "" => "a program on events".to_string(),
                    r => format!("{r}: a page on events"),
                },
                error: false,
                html: None,
                template: None,
                live: None,
                views: Vec::new(),
            });
        }
    }
    for (at, root) in pages {
        let r = &mut results[at];
        let none = Vec::new();
        let had = kept.get(&r.id).unwrap_or(&none);
        if !root.chars().all(|c| c.is_alphanumeric() || c == '_') {
            r.output = format!("error a page on events is shown by its name (`page`), not as `{root}`");
            r.error = true;
            continue;
        }
        match start_live(started.take(), &src, &root, had) {
            Ok((page, l)) => {
                let page = Some(page).filter(|h| !h.is_empty());
                if l.left_out > 0 {
                    r.output = format!("{}\n({} of the events handed in before were left out: they no longer fit the program, or took too long to hand in again)", r.output, l.left_out);
                }
                r.html = page;
                r.template = None;
                r.live = Some(l);
            }
            Err(e) => {
                r.output = format!("error {e}");
                r.error = true;
            }
        }
    }
    Run {
        cells,
        results,
        typed,
    }
}
